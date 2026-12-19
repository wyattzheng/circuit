# 旧版数值基线

源目录为 ~/Downloads/AM-Bench，采集于 2026-12-19。以下均为旧模型的计算结果，尚未用实物校准。当前 Rust 分压器不包含这些整机模型。JSONL 每行一个实验。

| 文件 | 内容和复核入口 |
|---|---|
| after.jsonl | results/field-induction/compare.mjs 的 20 个输入及全矩阵和激励摘要 |
| gain.jsonl | results/contacts/verify.mjs 的 15 个插拔实验。固定各板的 CV，频率 990 kHz，valid 为假时不能解释成稳态增益 |
| trace.jsonl | results/device-ports/compare.mjs 的 4 个连续窗口。包括内部状态、采集码和声压摘要 |
| probes.jsonl | 每行 spec 传入 src/engine/compile.mjs 的 compile。n 为未知数个数，cv 单位 pF，gain 取 response(c,990000)，rows 记录按 m.nodes 索引的 m.x（V）和 m.A、m.E 的对角项。超外差增益含变频 |
| waveforms.jsonl | 分别以 {i:0} 和 {i:5} 构造 Capture。各调用两次 run({},memory)，第二次续用第一次的 memory。每路先对 JSON.stringify 的结果做 SHA-256 与 trace 比对，再按小端 Float32 从索引 0、25000、49992 各保留 8 个电压值。t 为旧版 stamp，单位秒 |

旧版信号噪声按 src/engine/signals.mjs 的 9001 + seq × 1000003 初始化，再逐字符用源名称混合。采用各行 spec 及旧版默认节目和环境。序号 i 为 0 至 2 时依次为两级直放、再生、超外差，3 至 5 为三级。接触模型采用 0.4 mm 容差，1 mm 后开始接通，4 mm 充分接触，5 mm 止挡。数据只包含数值片段及摘要，完整节目和可执行文件留在旧目录。
