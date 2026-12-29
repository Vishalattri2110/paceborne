// SPDX-License-Identifier: Apache-2.0
/// For paper: dark text on white, and tables that stay together.
pub const CSS: &str = "
@page { size: A4; margin: 16mm 14mm; }
* { box-sizing: border-box; }
body { font: 10.5pt/1.45 system-ui, sans-serif; color: #1b1f24; background: #fff; max-width: 182mm; margin: 0 auto; padding: 4mm; }
h1 { font-size: 20pt; margin: 0 0 1mm; }
h2 { font-size: 13pt; margin: 8mm 0 2mm; padding-top: 2mm; border-top: 0.4mm solid #1b1f24; break-after: avoid; }
h3 { font-size: 10.5pt; margin: 4mm 0 0; }
p { margin: 1mm 0; }
table { width: 100%; border-collapse: collapse; margin: 2mm 0; }
thead { display: table-header-group; }
tr, .short { break-inside: avoid; }
th { text-align: left; font-weight: 600; color: #4b535d; }
th, td { padding: 1mm 2mm 1mm 0; border-bottom: 0.2mm solid #d5dae0; vertical-align: top; }
td.n, th.n { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
figure { margin: 3mm 0; break-inside: avoid; }
figcaption { font-weight: 600; }
.charts { display: grid; grid-template-columns: 1fr 1fr; gap: 2mm 8mm; }
svg { width: 100%; max-width: 88mm; height: auto; display: block; }
.small, footer { color: #4b535d; font-size: 9pt; }
.sample { display: inline-block; border: 0.4mm solid #1b1f24; padding: 1mm 3mm; font-weight: 700; }
footer { margin-top: 8mm; border-top: 0.2mm solid #d5dae0; padding-top: 2mm; }
@media print { body { padding: 0; max-width: none; } }
@media screen and (max-width: 560px) { body { font-size: 9pt; padding: 3mm; } .charts { grid-template-columns: 1fr; } td.n, th.n { white-space: normal; } }
";
