# SPDX-License-Identifier: Apache-2.0
"""Makes Qwen3-TTS faster. The original runs two general text generators, one inside the other, and most of the time goes
into preparing work for the GPU. Here both networks are compiled, with fixed sizes, and take one call each per frame.
"""
import types

import torch
import torch.nn.functional as F

BATCH, ROOM = 24, 640


def turn(x, cos, sin):
    a, b = x.chunk(2, dim=-1)
    return x * cos + torch.cat((-b, a), dim=-1) * sin


def pick(scores, heat, chance):
    """One of the 50 likeliest codes, by the random numbers in `chance`."""
    best, which = torch.topk(scores.float() / heat, 50)
    return which.gather(1, (best - torch.log(-torch.log(chance))).argmax(-1, keepdim=True))


def attend(layer, x, cos, sin, heads, groups, remember, **mask):
    """One layer. `remember` stores the new keys and values and returns all of them."""
    n, length, _ = x.shape
    s, h = layer.self_attn, layer.input_layernorm(x)
    q = turn(s.q_norm(s.q_proj(h).view(n, length, heads, s.head_dim)).transpose(1, 2), cos, sin)
    k = turn(s.k_norm(s.k_proj(h).view(n, length, groups, s.head_dim)).transpose(1, 2), cos, sin)
    k, v = remember(k, s.v_proj(h).view(n, length, groups, s.head_dim).transpose(1, 2))
    if length == 1:
        # The heads of a group look at the same keys, so they can go as several questions of one head.
        q = q.view(n, groups, heads // groups, s.head_dim)
    else:
        k, v = k.repeat_interleave(heads // groups, 1), v.repeat_interleave(heads // groups, 1)
    seen = F.scaled_dot_product_attention(q, k, v, **mask).reshape(n, heads, length, s.head_dim)
    x = x + s.o_proj(seen.transpose(1, 2).reshape(n, length, -1))
    return x + layer.mlp(layer.post_attention_layernorm(x))


class Fast:
    def __init__(self, talker):
        self.talker, self.small = talker, talker.code_predictor
        weight = talker.codec_head.weight
        self.device, self.kind = weight.device, weight.dtype
        c, d = talker.config, self.small.config
        self.heads, self.groups, self.steps = c.num_attention_heads, c.num_key_value_heads, d.num_code_groups - 1
        self.small_heads, self.small_groups = d.num_attention_heads, d.num_key_value_heads
        self.cos, self.sin = self.waves(self.small.model.rotary_emb, self.steps + 1)
        self.far_cos, self.far_sin = self.waves(talker.model.rotary_emb, ROOM)
        shape = (BATCH, self.groups, ROOM, talker.model.layers[0].self_attn.head_dim)
        # One tensor for each layer: parts of a larger one would be copied as a whole at every step.
        self.keys, self.values = ([torch.zeros(shape, device=self.device, dtype=self.kind) for _ in talker.model.layers] for _ in range(2))
        self.open = torch.zeros(BATCH, 1, 1, ROOM, dtype=torch.bool, device=self.device)
        self.used = torch.zeros(BATCH, c.vocab_size, dtype=torch.bool, device=self.device)
        self.barred = torch.zeros(c.vocab_size, dtype=torch.bool, device=self.device)
        # Without this mark the compiler makes no recording of the GPU's work for a network that writes to them.
        for x in (*self.keys, *self.values, self.open, self.used):
            torch._dynamo.mark_static_address(x)
        self.codes = torch.compile(self.codes_of, mode="reduce-overhead", fullgraph=True, dynamic=False)
        self.next = torch.compile(self.next_of, mode="reduce-overhead", fullgraph=True, dynamic=False)

    def waves(self, rotary, length):
        """Cosines and sines of the places. All three axes of the big network are equal for speech."""
        places = torch.arange(length, device=self.device)[None].float()
        angles = places[..., None] * rotary.inv_freq.to(self.device).float()
        angles = torch.cat((angles, angles), dim=-1)
        return angles.cos().to(self.kind), angles.sin().to(self.kind)

    def codes_of(self, x, heat, chance):
        """The 15 other codes of a frame, from the state of the big network and the first code."""
        layers, out, at = self.small.model.layers, [], 0
        old = [None] * len(layers)
        for step in range(self.steps):
            x = self.small.small_to_mtp_projection(x)
            length = x.shape[1]
            cos, sin = self.cos[:, None, at : at + length], self.sin[:, None, at : at + length]
            for i, layer in enumerate(layers):

                def remember(k, v):
                    old[i] = (k, v) if old[i] is None else (torch.cat((old[i][0], k), 2), torch.cat((old[i][1], v), 2))
                    return old[i]

                x = attend(layer, x, cos, sin, self.small_heads, self.small_groups, remember, is_causal=length > 1)
            at += length
            code = pick(self.small.lm_head[step](self.small.model.norm(x[:, -1])), heat, chance[step])
            out.append(code)
            x = self.small.model.codec_embedding[step](code)
        return torch.cat(out, dim=1)

    def next_of(self, code, others, text, at, places, heat, penalty, bar, chance):
        """Puts a finished frame into the big network and picks the first code of the next one."""
        x = self.talker.model.codec_embedding(code)
        for i in range(self.steps):
            x = x + self.small.model.codec_embedding[i](others[:, i : i + 1])
        x = x + text
        self.open.index_fill_(3, at, True)
        cos, sin = self.far_cos[0][places][:, None], self.far_sin[0][places][:, None]
        for i, layer in enumerate(self.talker.model.layers):

            def remember(k, v):
                return self.keys[i].index_copy_(2, at, k), self.values[i].index_copy_(2, at, v)

            x = attend(layer, x, cos, sin, self.heads, self.groups, remember, attn_mask=self.open)
        state = self.talker.model.norm(x)
        return self.choose(state, heat, penalty, bar, chance), state

    def choose(self, state, heat, penalty, bar, chance):
        scores = self.talker.codec_head(state[:, -1]).float()
        scores = torch.where(self.used, torch.where(scores > 0, scores / penalty, scores * penalty), scores)
        code = pick(scores.masked_fill(bar, -1e9), heat, chance)
        self.used.scatter_(1, code, True)
        return code

    def generate(self, inputs_embeds, attention_mask, trailing_text_hidden, tts_pad_embed, max_new_tokens, temperature,
                 repetition_penalty, suppress_tokens, eos_token_id, subtalker_temperature, **_):
        n, length, _ = inputs_embeds.shape
        rows = torch.arange(BATCH, device=self.device).clamp(max=n - 1)
        frames = min(max_new_tokens, ROOM - length - 1)
        number = lambda x: torch.tensor(float(x), device=self.device)
        heat, small_heat, penalty = number(temperature), number(subtalker_temperature), number(repetition_penalty)
        mask = attention_mask[rows]
        places = (mask.long().cumsum(-1) - 1).clamp(min=0)
        first = self.talker.model(inputs_embeds=inputs_embeds[rows], attention_mask=mask, position_ids=places[None].expand(3, -1, -1), use_cache=True)
        for i, layer in enumerate(first.past_key_values.layers):
            self.keys[i][:, :, :length].copy_(layer.keys)
            self.values[i][:, :, :length].copy_(layer.values)
        self.open.zero_()
        self.open[:, 0, 0, :length] = mask.bool()
        self.used.zero_()
        self.barred.zero_()
        self.barred[suppress_tokens] = True
        early = self.barred.clone()
        early[eos_token_id] = True
        rand = lambda *shape: torch.rand(*shape, 50, device=self.device).clamp_(1e-9, 1 - 1e-7)
        state = first.last_hidden_state[:, -1:]
        del first
        code = self.choose(state, heat, penalty, early, rand(BATCH))
        text, pad = trailing_text_hidden[rows], tts_pad_embed.expand(BATCH, 1, -1)
        place = mask.long().sum(-1, keepdim=True)
        done = torch.zeros(BATCH, dtype=torch.bool, device=self.device)
        out = [((state[:n],), None)]
        # Every input keeps a name until the call is over: a recorded network must find its inputs alive.
        spots = [torch.tensor([length + t], device=self.device) for t in range(frames)]
        for t in range(frames):
            torch.compiler.cudagraph_mark_step_begin()
            both, luck = torch.cat((state, self.talker.get_input_embeddings()(code)), dim=1), rand(self.steps, BATCH)
            others = self.codes(both, small_heat, luck).clone()
            out.append(((state[:n],), torch.cat((code, others), dim=1)[:n]))
            done |= code[:, 0] == eos_token_id
            if t % 8 == 7 and bool(done.all()):
                break
            words = (text[:, t : t + 1] if t < text.shape[1] else pad).clone()
            now, bar, luck = place + t, early if t < 1 else self.barred, rand(BATCH)
            new, after = self.next(code, others, words, spots[t], now, heat, penalty, bar, luck)
            code, state = new.clone(), after.clone()
        return types.SimpleNamespace(hidden_states=out)


def quicken(model):
    fast = Fast(model.talker)
    model.talker.generate = fast.generate
    whole = model.speech_tokenizer.decode

    def decode(items):
        """A few at a time, because the sounds need much memory."""
        out, rate = [], 0
        for at in range(0, len(items), 4):
            some, rate = whole(items[at : at + 4])
            out += some
        return out, rate

    model.speech_tokenizer.decode = decode
