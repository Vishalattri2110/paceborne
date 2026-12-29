// SPDX-License-Identifier: Apache-2.0
//! Reads Opus from an Ogg stream (RFC 3533 and RFC 7845), as much of it as our own clips need.

use crate::RATE;
use opus_decoder::OpusDecoder;

/// The packets of the first stream.
fn packets(mut data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    let mut open: Vec<u8> = Vec::new();
    while data.len() >= 27 {
        if &data[..4] != b"OggS" {
            return None;
        }
        let count = usize::from(data[26]);
        let sizes = data.get(27..27 + count)?;
        let mut at = 27 + count;
        for &size in sizes {
            open.extend(data.get(at..at + usize::from(size))?);
            at += usize::from(size);
            if size < 255 {
                out.push(std::mem::take(&mut open));
            }
        }
        data = &data[at..];
    }
    Some(out)
}

/// The sound as one channel at `RATE`, or nothing when the bytes are damaged.
pub fn decode(data: &[u8]) -> Option<Vec<f32>> {
    let packets = packets(data)?;
    let head = packets.first().filter(|h| h.len() >= 19 && h.starts_with(b"OpusHead"))?;
    let channels = usize::from(head[9]).clamp(1, 2);
    let skip = usize::from(u16::from_le_bytes([head[10], head[11]]));
    let mut decoder = OpusDecoder::new(RATE, channels).ok()?;
    let mut buffer = vec![0.0; decoder.max_frame_size_per_channel() * channels];
    let mut out = Vec::new();
    for packet in packets.iter().skip(2) {
        let frames = decoder.decode_float(packet, &mut buffer, false).ok()?;
        out.extend(buffer[..frames * channels].chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32));
    }
    // The first samples only warm the decoder up, and the stream's own length cuts the end.
    let end = length(data).map_or(out.len(), |n| (n as usize).min(out.len()));
    Some(out.get(skip.min(end)..end)?.to_vec())
}

/// The position after the last sample, from the last page.
fn length(data: &[u8]) -> Option<u64> {
    let at = data.windows(4).rposition(|w| w == b"OggS")?;
    Some(u64::from_le_bytes(data.get(at + 6..at + 14)?.try_into().ok()?))
}
