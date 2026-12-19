# Circuit · Rust 工作台迁移计划

**本轮交付为本地设计稿。** 目标目录是 `~/circuit`。现有 `~/Downloads/AM-Bench` 保留为可运行的对照版本。下面的目录、接口、提交和发布步骤都属于后续开发。

## 1. 先定五个边界

| 问题 | 建议 |
| --- | --- |
| 谁定义基本接口？ | 独立的 `circuit-core` 定义 `Element`、`Interaction` 和组装电路的 `Circuit`。`solver` 和元件库共同依赖它。 |
| 哪些用 Rust trait？ | `Element` 和 `Interaction` 是扩展点。`Circuit` 用具体结构体统一管理连接和展开，通过 `into_element()` 封装成可复用元件。 |
| 一个元件一个文件吗？ | 每个独立模型一个文件。同一模型的不同参数、同一种器件的不同实例共用实现。复杂仪器按内部电路分目录。 |
| 元件要持有 3D 对象吗？ | 实物可提供局部几何、端口锚点和显示面。电路实例决定摆放，View 拥有网格、材质、纹理和相机。纯电气元件可省略外观。 |
| 一个 HTML 对应什么？ | 一个可离线打开的应用，一次运行一个根电路。根电路可以包含任意层次的子电路。切换直放、再生和超外差时替换接收机子电路。 |

AM 应用的操作目标是打开 HTML 就看到三维工作台。把探头接到 Q2 集电极、旋转调谐电容、拔出 50b 蓝线，都通过场景里的实物完成。同一电路版本的示波器屏幕、耳机声音和仪表读数共享电路参数与接线，保留各自的采样时钟。

## 2. 仓库布局

使用一个 Cargo workspace。首期四个库和一个应用。目录按依赖关系组织，模块按物理职责组织。下面只列代表性文件，实际迁移到相应功能时再创建。

```text
circuit/
├── Cargo.toml                         workspace 和共用依赖
├── Cargo.lock
├── rust-toolchain.toml
├── README.md
├── PLAN.md
├── packages/
│   ├── core/                         circuit-core
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── element.rs            元件接口、实例标识
│   │       ├── circuit.rs            连接、端口、子电路
│   │       ├── interaction.rs        发现、展开、来源
│   │       ├── geometry.rs           坐标系、几何、锚点
│   │       └── equation.rs           方程贡献、状态和观测接口
│   ├── solver/                       circuit-solver
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── assemble.rs           未知量编号和矩阵装配
│   │       ├── linear.rs
│   │       ├── operating_point.rs
│   │       ├── ac.rs
│   │       └── transient.rs
│   ├── elements/                     circuit-elements
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── passive/              resistor.rs、capacitor.rs、inductor.rs
│   │       ├── semiconductor/        bjt.rs、s9018.rs、diode.rs、two_ap10.rs
│   │       ├── interconnect/         wire.rs、pin.rs、socket.rs、breadboard.rs
│   │       ├── interactions/         contact.rs、electrostatic.rs、induction.rs
│   │       ├── radio/                ferrite_rod.rs、if_transformer.rs、station.rs
│   │       ├── instruments/          probe.rs、adc.rs、lcd.rs、scope/、dp100/
│   │       └── audio/                headphones.rs
│   └── view/                         circuit-view
│       └── src/
│           ├── lib.rs
│           ├── scene.rs              场景实例和增量更新
│           ├── input.rs              选取、拖动、旋钮
│           └── render.rs             网格、材质、屏幕纹理
└── apps/
    └── am-bench/
        ├── Cargo.toml
        ├── src/
        │   ├── lib.rs                应用入口
        │   ├── bench.rs              工作台根电路和默认摆放
        │   ├── receiver/             direct.rs、regenerative.rs、superhet.rs
        │   ├── kernel.rs             活动电路、时钟、命令和版本
        │   └── web.rs                浏览器启动、消息和音频输出
        ├── web/index.html            单个画布和必要控件的模板
        └── tests/                    整机验收和小型参考数据
```

每个库自有 `Cargo.toml` 和测试。根目录不另放一套源码。打包生成的 `dist/am-bench.html`、`target/` 和大段实验记录放在版本控制之外。初期只为一个应用服务的 Kernel 留在应用里。第二个应用确实需要相同时钟和会话逻辑时再提取公共库。

**依赖方向**　箭头表示左侧依赖右侧。

```text
apps/am-bench ─┬─→ circuit-elements ─┐
               ├─→ circuit-solver ───┼─→ circuit-core
               ├─→ circuit-view ─────┤
               └─────────────────────┘
```

- `core` 不依赖另外三个库。元件和交互可由工作区之外的 Rust crate 实现。
- `solver` 不导入元件库，不按型号、元件编号或收音机接法分支。元件也不调用求解器。
- `view` 只消费几何、观测和允许的操作。需要显示什么由应用绑定到具体实例。
- `Q1`、`J4`、`50b` 和 990 kHz 等具体选择留在应用装配。面包板库知道簧片与孔位结构，接触规则只看匹配条件。

## 3. Rust 接口怎么划分

以下是接口草图。类型名用来说明依赖方向，最终签名随最小电路验证后确定。

```rust
// circuit-core
pub trait Element {
    fn ports(&self) -> &[Port];
    fn stamp(&self, pins: &Bindings, out: &mut dyn Stamp) -> Result<()>;
    fn features(&self, out: &mut Features) {}
}

pub trait Interaction {
    fn expand(&self, group: &Participants, out: &mut Expansion) -> Result<()>;
}

impl Circuit {
    pub fn add(&mut self, part: impl Element + 'static) -> Result<InstanceId>;
    pub fn connect(&mut self, a: Endpoint, b: Endpoint) -> Result<()>;
    pub fn register(&mut self, rule: impl Interaction + 'static);
    pub fn into_element(self) -> Result<Assembly>;
    pub fn expand(&self) -> Result<ExpandedCircuit>;
}

// circuit-solver
impl Solver {
    pub fn compile(root: &Circuit) -> Result<Self>;
    pub fn operating_point(&mut self) -> Result<OperatingPoint>;
    pub fn ac(&self, hz: f64, input: Excitation) -> Result<Response>;
    pub fn advance(&mut self, window: Window) -> Result<SampleBlock>;
}
```

### 元件、实例和状态

- `Element` 描述模型。电阻的参数和方程放在 `resistor.rs`。R1、R2 是两个实例。若 S9018 与通用 BJT 共用方程，`s9018.rs` 只保留型号参数及验证用例。
- `Circuit` 拥有实例标识、固定接线、节点端口、支路端口、姿态和交互规则。子电路只暴露声明过的端口。相同中周装两次，各自有局部节点和状态。用稳定标识连接，显示名称可随时更改。
- `Assembly` 实现 `Element`。展开时递归解析子电路，内部元件只贡献一次方程。DP100、示波器和中周都能封装成这种元件。ADC、液晶可继续使用符合接口的行为模型。
- `Stamp` 的接口属于 core，矩阵装配实现属于 solver。线性元件贡献导纳、支路和储能项。非线性元件提供残差、雅可比和电荷关系。噪声源明确方向、谱密度与单位。
- 模型定义可共享。积分历史、控制器记忆和仪表状态按实例隔离。每个时间窗求出候选状态，收敛后一起提交。失败时保留原时钟和已接受状态。

### 求解与显示的交界

`Kernel` 持有根电路、当前求解会话和仿真时钟。View 发送 `MovePin`、`SetValue`、`AttachProbe` 等带实例标识的命令。应用校验命令并修改电路，拓扑变化时重新装配。求解返回带版本与时间戳的只读快照。View 可以丢弃过时的显示帧，求解进度和音频时钟独立推进。

### 交互如何进入电路

1. 解析子电路和端口，把局部坐标转换到相应的物理坐标系。收集端子、导体表面、绕组、回路等能力。
2. 先解析接触，更新本次展开副本的端点和串联参数。裸露金属、位置、方向、插入深度和孔位占用决定通断。相交的绝缘导线不会自动接通。
3. 静电和磁耦合读取更新后的端点。由规则生成普通电容、互感等元件，记录来源。显式互感优先。避免把导线接触电阻和热噪声算两次。
4. 校验悬空端口、冲突、无源性和重复生成。每次从原始定义展开，导出记录不会在下一次装配时叠加。
5. `Solver::compile(&root)` 调用上述展开过程，装配通用方程。牛顿迭代、积分和线性代数只处理数值。空间规则无需在每个射频采样点重新运行。

新增一种可用现有方程表达的交互时，添加能力数据、一个规则实现和测试，在相应电路注册即可。若需要新的时间积分方法或特殊数值原语，再评估对 solver 的扩展。

## 4. 3D 工作台和单文件应用

### 一份几何，两种用途

实物模型提供可选的 `Body`，包含局部尺寸、导线路径、裸露端、旋钮轴和显示面。实例提供 `Pose`。统一使用 SI 单位，面包板输入、标注和旧数据导入在边界转换毫米与米。物理计算保留双精度。

- 接触和场计算读取真实的导体、材料与位置。View 用相同的位置和尺寸生成显示网格。颜色、倒角、文字、相机和渲染精度留在 View。移动相机不会改动电路。
- 物理上存在而不可直接看见的寄生电容可以没有外观。一个封装可画成一个外壳，内部可以有很多元件。金属簧片等实际参与场计算的隐藏结构仍保留几何。
- LCD 提供像素帧，View 将它贴到示波器屏幕。耳机提供声压序列，应用把它交给音频输出。示波器采样、屏幕回流、探头负载和耳机状态继续由各自模型处理。
- 拖动中可预览位置。松手后提交放置命令，内核重新判定接触、耦合和初始状态。按电路版本丢弃过时读数。沿用分段重算的假设，首期不模拟连续机械反弹。

**验收动作**　把蓝色跳线从 50b 拔出。线头和 C3 输入成为两个独立节点，导线仍存在并参与电容及互感计算。画面显示悬空端和新的仪表读数。插回后恢复原拓扑，不多出第二份接触电阻。

### 一个 HTML，一个应用，一个活动根电路

```text
AmBench
├── 桌面、面包板、电源和供电线
├── 电台、传播环境和磁棒
├── 当前接收机及其检波、音频链
├── 耳机
└── 示波器和探头
```

所有设备共同求解。测量本身可以改变被测电路。以后做独立的电源或示波器实验，另建 `apps/` 下的应用入口，复用同一套库。

- 首页直接显示 3D 工作台。保留暂停、复位、接法切换和必要状态。选中实物后才展开其参数。试听、调谐和接探头优先通过场景操作。批量分析和历史对照留给测试或独立工具。
- 建议 Rust 编写场景、交互和渲染逻辑，首版采用 WebGL2。浏览器侧保留必要的 HTML、CSS 和少量启动胶水。物理模型、控制器和方程只有 Rust 一份实现。
- 单个 Worker 串行求解，主线程处理输入和渲染。初始化传一次静态几何，后续按块传读数、像素、音频和变化的姿态。显示刷新率不决定模拟时钟。
- 构建时内嵌 WASM、启动代码和必要资源。双击 `dist/am-bench.html` 即可离线运行。先用小场景验证 `file://` 下的 Worker、音频手势和浏览器兼容性。避免把所有历史录波、音频和实验报告装进应用。

## 5. 迁移路线与验收

当前旧版已经有 Rust 数值核心，但 `native/build.rs` 仍会启动 Node，把 JS 器件方程编译到 Rust。矩阵装配、交互、布局和仪表行为还分布在 JS 中。迁移时先打通一个小电路，再逐段替换，保留旧版供并行核对。

| 旧工程入口 | 迁移目标 |
| --- | --- |
| `src/engine/circuit.mjs`、`interactions.mjs`、`equations.mjs` | 端口、定义和方程协议进入 core，矩阵编号、装配和工作点线性化进入 solver |
| `native/src/`、`src/engine/solver.mjs` | 把数值内核提取为原生 Rust 库。浏览器绑定留在应用入口，去掉生产路径上的 Node 依赖 |
| `src/engine/elements.mjs`、`fast-laws.mjs`、`port-laws.mjs`、`contacts.mjs`、`field.mjs`、`induction.mjs` | 器件和交互在 elements 中直接实现。复用同一份器件方程进行偏置、线性化和瞬态计算 |
| `src/engine/wiring.mjs`、`breadboard.mjs`、`src/layout.js` | 通用几何放入 core，器件尺寸和可复用簧片结构放入 elements，具体接法和放置放入应用 |
| `src/kernel.mjs`、`workbench.mjs`、`space/`、`src/index.html` | 会话进入应用，通用渲染与拾取进入 view。将仪表采集与屏幕驱动移回对应设备模块 |

| 阶段 | 工作内容 | 完成判据 |
| --- | --- | --- |
| 0 · 固定基线 | 从旧版导出最小输入、关键数值、采样种子和测试条件，记录各模型假设 | 能复现默认整机、断开 50b、反转反馈绕向和切换中周四类行为 |
| 1 · 最小电路 | 建 workspace。实现端口、电路、R、C、电压源及直流和瞬态求解。提取已有 Rust 线性代数，解开 N-API 绑定 | 两只 1 kΩ 电阻对 6 V 分压得到 3 V。RC 阶跃在一个时间常数时达到终值约 63.2%。同一子电路复用两次互不干扰 |
| 2 · 最小应用 | 用 Rust 实现插针、簧片、接触规则和最小渲染。先在 3D 分压电路验证完整输入与显示链 | 断网打开单个 HTML，拔插改变实际读数。镜头移动不触发求解。命令过期或失败不覆盖新结果 |
| 3 · 元件和求解 | 迁移电感、互感、交流、非线性、热噪声和散粒噪声。直接用 Rust 表达器件方程，移除新项目对 JS 方程生成器的依赖 | 对照 S9018 偏置、2AP10 小信号检波、磁棒和 455 kHz 中周响应。原生与 WASM 共用测试输入 |
| 4 · 完整接收机 | 迁移传播、静电与磁场、材料、分布供电、再生、混频和各接法。将旧版布局里的回路积分与磁场计算归入模型侧 | 六种接法、两种电源和 20 组对照通过。验证换孔、地夹拔出、反馈反接、自动调谐与固定 CV 的区别 |
| 5 · 仪器和听感 | 迁移 DP100 控制器、示波器、ADC、液晶、耳机、试听和检查点 | 连续两个 50,000 点时间窗可续算。关闭再打开渲染不改变电路状态。检查探头负载、采集码、像素、回流和声压 |
| 6 · 交付 | 简化场景，完成单文件打包和断网回归，记录性能与模型限制 | 同一套源码通过原生与 WASM 验证。独立目录中仅放 HTML 也能从冷启动求解、换件、插拔和试听 |

**先保住精度。** 沿用现有串行求解策略。首轮不同时改变积分方法、时间步和物理参数。旧宽带路径为 200 MS/s，每窗 50,000 点，时长 250 µs。先比较结果和耗时，再决定是否优化。试听与示波器分别对照各自的参考路径。

### 对照数据

旧工程路径均相对 `~/Downloads/AM-Bench/`。下列记录用于检查迁移一致性，实物准确度另行标定。

| 旧记录 | 新项目核对项 |
| --- | --- |
| `results/contacts/tests.log` | 已通过的 125 项旧版测试。逐类登记等价 Rust 测试或浏览器验收，标明尚未迁移的覆盖面 |
| `results/contacts/after.jsonl` | 20 组电路矩阵、互感、激励、调谐和增益。迁移前补存带端口名的原始数值，便于定位误差 |
| `results/contacts/trace.jsonl` | 直放和超外差各两段连续记录的摘要。补充原始采样片段，比较波形、时钟和状态 |
| `results/contacts/gain.jsonl` | 三级直放固定 51.17 pF，拔出 50b 后检波前载波电压约剩 1.49%。三级再生在该板自身的 54.75 pF 下拔线后失稳，应保留告警 |

拓扑、连接来源、通断、时序和端口极性要求一致。浮点结果先按稳定标识对齐，再按各物理量的绝对和相对误差核对。可逐字节比较的记录继续保留摘要。跨平台舍入差异需可解释，尤其要单独检查接近起振的电路。

## 6. 下一次开发会话

1. 从 `~/circuit` 开始。先检查目录内容，保留本计划。开发时初始化本地 Git 和 Cargo workspace，把工具链版本锁在项目里。本机已装 Rust 1.98.0 及对应的 `wasm32-unknown-unknown` 目标。
2. 第一项可执行交付是本地分压器与 RC 测试。第二项是能拔插的最小离线 HTML。每次提交保持一个可验证的变化，后续开发、测试和提交都在这个目录进行。
3. 本轮不创建 GitHub 仓库，不提交，不推送。后续确定启用远端后，再创建 `circuit` 仓库、关联 `origin` 并推送。首次推送前检查资源授权和忽略规则，避免把旧版整包、程序录音或大体积构建产物一并发布。
