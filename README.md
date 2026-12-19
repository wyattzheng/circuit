# Circuit

主程序在 [dist/am-bench.html](dist/am-bench.html)。构建后双击即可离线运行。打开后直接进入木桌全景。底部白色浮栏可以切换直放、再生、超外差，右侧扬声器控制循环试听。预设包含旧版求解记录，换件后由本地 Worker 重算。

- 在空白处拖动旋转，滚轮或双指缩放。轻点桌面或按 Esc 回全景。
- 点示波器、磁棒、电源或面包板切入近景。点空气可变电容调谐，点有可调属性的器件换值。点按或拖动蓝线 50b 端可以拔插。
- 常驻入口只保留以上三种方案及试听。旧长页已隐藏。旧控制器所需的输入、表格及仪表镜像仍在 HTML 内部，六种接法可通过测试接口切换。改线后宽带窗口按新参数重算，未生成对应音频时试听键不可用。
- [桌面预览](dist/desktop.png) · [竖屏预览](dist/portrait.png) · [横屏预览](dist/landscape.png)

[分压器](dist/divider.html) 是验证新求解器的独立实验。它使用一块小板和理想 6 V 电源，仅用于检查 50b 插拔、元件换值、直流和上电瞬态。它的上电响应图直接展示模拟节点电压，未经过 AM 仪表链。

## 已经接入的边界

| 模块 | 责任 |
| --- | --- |
| [core](packages/core/src) | 定义 Element、Circuit、Interaction、Stamp、ClockedElement、Surface 和 DisplayState。按子电路作用域解析端点和位置，保留交互生成来源 |
| [solver](packages/solver/src) | 接受根电路，装配线性方程。串行主元 LU、直流、单位相量交流、定步长梯形积分。求解成功后提交整个窗口 |
| [elements](packages/elements/src) | R、L、C、绕组损耗、互感、寄生电容、四端口中周、电压源、针尖、簧片、接触规则、时钟驱动 TFT、背光和存储单元。绑定相同 net 名表示理想连接，物理接触两侧必须是不同节点 |
| [view](packages/view) | 网格和相机使用几何属性。AM 全景由 Rust 根据物体包围盒、画幅和底栏安全区计算，竖屏调整相机，不改工作台布局。两个应用复用同一木纹着色器。显示面只接收尺寸和 RGBA，3D 纹理及放大视图共用这一帧 |
| [AM 应用](apps/am-bench) | 830 孔板的孔位、166 × 55 mm 外形、Φ10 × 200 mm 磁棒及 63∶14 匝、两块屏幕的尺寸和过渡适配层 |
| [分压器应用](apps/divider) | 使用上述新电气库。按修订号提交一次从零上电的实验。画面读取已接受的快照，相机独立于求解时钟 |

## 完整 AM 工作台的迁移范围

[中周](packages/elements/src/radio/if_transformer.rs) 是四端口子电路，包含三段带损耗绕组、三组互感、调谐电容和两只寄生电容。互感端口明确绑定到同一作用域的支路电流。Rust/WASM 输出展开后的连接与参数，过渡适配器把它们交给原整机求解器。次级耦合或仅谐振由接收机外部接线决定。原生测试以 446、455、464 kHz、三种型号和两种负载核对旧模型。

原来的其他接收机模型、静电与磁场、非线性求解、ADC、触发、采集存储、光栅化、DP100 供电与计量、耳机和 Three.js 场景仍由 AM-Bench 的 JS 和原 Rust/WASM 配合。新线性求解器尚未接管整机。旧布局和视图仍有固定几何常量，当前场景适配器逐项接入新属性。修改磁棒匝数等物理参数时仍需同步核对旧电气定义。

示波器的 320 × 240 TFT 和 DP100 的 160 × 80 IPS 都经过 [Rust 面板模型](packages/elements/src/instruments/tft.rs)，求解与显示回放两个 Worker 均绑定该模型。输入包含 RGB565、时钟、供电和上次状态。每块屏幕独立保存像素电压、透光率、行锁存和扫描相位。行电荷回到原行驱动器，背光采用 LED 和恒流负载的近似模型。View 不从射频采样点自行画波形。旧预设的初始采集和液晶检查点可直接恢复，后续扫描继续更新。模型尚未经过实物标定。

## 构建和核对

Rust 工具链与 WASM 目标见 [rust-toolchain.toml](rust-toolchain.toml)。完整 AM 打包还依赖 Node、本机原工程、其 space/node_modules 内的 esbuild 和 three、原始模型与 outputs/Bench.html 内嵌的求解资源和记录。默认从 ~/Downloads/AM-Bench 只读加载。可将 AM_BENCH_SOURCE 指向相同版本的参考工程。构建时会核对原数值内核的源码指纹。浏览器测试还需 Puppeteer 和 Chrome，可通过 CHROME 指定浏览器路径。发布物中已内嵌运行依赖，打开 HTML 时无需原工程或服务器。

```sh
cargo test --workspace --locked
./build.sh
node apps/am-bench/tests/panel.mjs
node apps/am-bench/tests/offline.mjs
node apps/am-bench/tests/receivers.mjs
node apps/am-bench/tests/if-browser.mjs
node apps/am-bench/tests/viewport.mjs
./apps/divider/build.sh
node apps/divider/tests/offline.mjs
```

- 面板测试对比旧 JS 和 Rust/WASM 的预热、续帧、分段行扫描、弱供电和背光关闭。三种尺寸的测试向量均得到相同 RGBA。行电荷按绝对误差检查。
- 离线验收将单个 HTML 复制到临时目录，禁网启动，读取两块屏幕，切换视角，把 R1 改为 5.1 kΩ，验证新的电路版本及连续 50,000 点窗口。截图保存在 dist/。
- 接收机验收核对六种接法的预设标识及 CV，随后实际拔出并插回两级直放的 50b，检查悬空端和重算结果。
- 整机中周测试强制浏览器 Worker 重新计算两级、三级超外差的两种输出接法，比较各中周初级和检波输入的电压。触控测试使用 Chrome 模拟五种尺寸，检查浮栏、方案切换、试听状态、调谐弹层和截图。真实手机上的 WebGL 性能及本地文件打开方式仍需验证。
- [旧版参考数据](apps/am-bench/tests/reference/README.md) 是迁移对照。完整射频链的 20 组数值仍需随后续迁移逐项验证。下一步优先处理 S9018 和 2AP10 的非线性工作点、结电荷和噪声。

[原始迁移计划](PLAN.md) 保留设计背景。构建物、截图和节目素材不纳入 Git。
