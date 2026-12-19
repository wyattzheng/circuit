# Circuit

主程序在 [dist/am-bench.html](dist/am-bench.html)。构建后双击即可离线运行。用上方切换直放、再生、超外差及是否加一级，点「磁棒」「示波器」「电源」观察实物。点右上角「参数与测量」打开调谐、元件、示波器、试听和测量面板。预设包含旧版求解记录，换件后由本地 Worker 重算。

[分压器](dist/divider.html) 是验证新求解器的独立实验。它使用一块小板和理想 6 V 电源，仅用于检查 50b 插拔、元件换值、直流和上电瞬态。它的上电响应图直接展示模拟节点电压，未经过 AM 仪表链。

## 已经接入的边界

| 模块 | 责任 |
| --- | --- |
| [core](packages/core/src) | 定义 Element、Circuit、Interaction、Stamp、ClockedElement、Surface 和 DisplayState。按子电路作用域解析端点和位置，保留交互生成来源 |
| [solver](packages/solver/src) | 接受根电路，装配线性方程。串行主元 LU、直流、单位相量交流、定步长梯形积分。求解成功后提交整个窗口 |
| [elements](packages/elements/src) | R、L、C、电压源、针尖、簧片、接触规则、时钟驱动 TFT、背光和存储单元。绑定相同 net 名表示理想连接，物理接触两侧必须是不同节点 |
| [view](packages/view) | 网格和相机使用几何属性。显示面只接收尺寸和 RGBA，3D 纹理及放大视图共用这一帧 |
| [AM 应用](apps/am-bench) | 830 孔板的孔位、166 × 55 mm 外形、Φ10 × 200 mm 磁棒及 63∶14 匝、两块屏幕的尺寸和过渡适配层 |
| [分压器应用](apps/divider) | 使用上述新电气库。按修订号提交一次从零上电的实验。画面读取已接受的快照，相机独立于求解时钟 |

## 完整 AM 工作台的迁移范围

原来的收音机、静电与磁场、非线性求解、ADC、触发、采集存储、光栅化、DP100 供电与计量、耳机和 Three.js 场景仍由 AM-Bench 的 JS 和原 Rust/WASM 配合。新线性求解器尚未接管整机。旧布局和视图仍有固定几何常量，当前场景适配器逐项接入新属性。修改磁棒匝数等物理参数时仍需同步核对旧电气定义。

示波器的 320 × 240 TFT 和 DP100 的 160 × 80 IPS 都经过 [Rust 面板模型](packages/elements/src/instruments/tft.rs)，求解与显示回放两个 Worker 均绑定该模型。输入包含 RGB565、时钟、供电和上次状态。每块屏幕独立保存像素电压、透光率、行锁存和扫描相位。行电荷回到原行驱动器，背光采用 LED 和恒流负载的近似模型。View 不从射频采样点自行画波形。旧预设的初始采集和液晶检查点可直接恢复，后续扫描继续更新。模型尚未经过实物标定。

## 构建和核对

Rust 工具链与 WASM 目标见 [rust-toolchain.toml](rust-toolchain.toml)。完整 AM 打包还依赖 Node、本机原工程、其 space/node_modules 内的 esbuild 和 three、原始模型与 outputs/Bench.html 内嵌的求解资源和记录。默认从 ~/Downloads/AM-Bench 只读加载。可将 AM_BENCH_SOURCE 指向相同版本的参考工程。构建时会核对原数值内核的源码指纹。浏览器测试还需 Puppeteer 和 Chrome，可通过 CHROME 指定浏览器路径。发布物中已内嵌运行依赖，打开 HTML 时无需原工程或服务器。

```sh
cargo test --workspace --locked
./build.sh
node apps/am-bench/tests/panel.mjs
node apps/am-bench/tests/offline.mjs
node apps/am-bench/tests/receivers.mjs
./apps/divider/build.sh
node apps/divider/tests/offline.mjs
```

- 面板测试对比旧 JS 和 Rust/WASM 的预热、续帧、分段行扫描、弱供电和背光关闭。三种尺寸的测试向量均得到相同 RGBA。行电荷按绝对误差检查。
- 离线验收将单个 HTML 复制到临时目录，禁网启动，读取两块屏幕，切换视角，把 R1 改为 5.1 kΩ，验证新的电路版本及连续 50,000 点窗口。截图保存在 dist/。
- 接收机验收核对六种接法的预设标识及 CV，随后实际拔出并插回两级直放的 50b，检查悬空端和重算结果。
- [旧版参考数据](apps/am-bench/tests/reference/README.md) 是迁移对照。完整射频链的 20 组数值仍需随后续迁移逐项验证。下一步优先迁移带损耗绕组和互感，用真实中周复用子电路，核对两种输出接法，再处理半导体工作点和噪声。

[原始迁移计划](PLAN.md) 保留设计背景。构建物、截图和节目素材不纳入 Git。
