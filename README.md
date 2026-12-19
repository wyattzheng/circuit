# Circuit

Circuit 是一个用 Rust 编写的电路求解系统。我用它搭了一个中波 AM 收音机工作台，模拟六个电台的节目调制、信号传播和磁棒天线接收。挪一根跳线，寄生电容和磁耦合就可能改变，连 455 kHz 的中频放大级也会受影响。我想在同样的弱台条件下比较直放、再生和超外差，找出各自的局限和关键元件，再挑出值得在实物上验证的接法。

![中波 AM 收音机仿真工作台，木桌上有磁棒天线、可变电容、面包板、电源和示波器](docs/images/am-bench.png)

## 架构

```text
Circuit（电路）定义接线和空间布局
├── Element      元件或子电路，提供端口和物理方程
└── Interaction  电场耦合 → 寄生电容，磁场耦合 → 互感

Circuit ──→ Solver（求解器）──→ 电路状态与仪表画面 ──┐
   └─────────────────────────→ 几何属性与布局 ───────┴──→ View（3D 视图）
```

电路可以封装成元件，继续拼成更大的电路。添加元件只需实现 [Element](packages/core/src/element.rs)，添加交互则实现 [Interaction](packages/core/src/interaction.rs) 并在电路中注册。只要现有方程能描述这些行为，就不用改求解器。以后，这套系统也可能扩展成更通用的物理模拟器。

## 操作

构建后双击 `dist/am-bench.html`，直接进入 3D 工作台。只复制这一个文件也能离线使用。浏览器需要支持 WebGL 2、WASM SIMD、Worker 和 Web Audio。

| 在工作台上操作 | 结果 |
| --- | --- |
| 点底部的直放、再生或超外差 | 切到该方案的两级默认接法。再次点击可以恢复默认值 |
| 拖动空白处，滚轮或双指缩放 | 转动或缩放视角。轻点空白处、按 Esc 或 Home 回到全景 |
| 点面包板、电源或示波器，再点一次 | 在近景中切换两级和三级、DP100 和干电池，或选择 10× 探头的测点 |
| 点空气可变电容 | 拖动调谐，或按加减键微调，再点应用。点对准可恢复 990 kHz 自动调谐 |
| 点可编辑的电阻、电容或 S9018 | 使用弹窗中的单位换值。电阻色环按两位有效数字显示 |
| 点按或上下拖动蓝线的 50b 端 | 拔出或插回。若当前接线存在不稳定的线性化极点，会提示检查接线 |
| 点再生反馈线圈或超外差中周 | 切换反馈极性或中周接法。仅谐振时使用另一套输出接线 |
| 点扬声器 | 循环试听当前接法的耳机输出。换件后第一次试听需要等待计算 |

## 工程边界

| 目录 | 职责 |
| --- | --- |
| [core](packages/core/src) | Rust 定义 `Element`、`Circuit`、`Interaction`、`Stamp`、`PortLaw`、`ClockedElement` 和显示接口。子电路可以封装成元件，端点在子电路内部解析 |
| [elements](packages/elements/src) | 电阻、电容、线圈、引线、接触、S9018、2AP10、中周、混频、耳机、开关电源桥、ADC 和液晶面板。器件拥有自己的物理方程 |
| [solver](packages/solver/src) | 接收根电路，展开并装配矩阵。计算直流工作点、交流响应、极点和瞬态。牛顿迭代只调用端口方程，不依赖元件库和应用 |
| [view](packages/view) | Rust 计算视角范围。浏览器侧提供木纹材质和显示面绑定。显示面只消费 RGBA 像素 |
| [am-bench](apps/am-bench/src) | 组装电路、处理接触与场耦合、准备调制和噪声激励，协调接收机、仪表、音频和数据发布 |
| [web](apps/am-bench/web) | Three.js 网格、灯光、相机、命中检测、交互、音频输出和 WASM 传输。计算与显示使用同一份 WASM 的两个实例，只有一个串行求解 Worker |
| [divider](apps/divider) | 独立的分压器实验，用小电路检查端口、子电路、接触和瞬态。AM 工作台没有依赖这个应用 |

元件通过 `stamp` 声明端点方程。非线性行为由 `PortLaw` 提供，带独立时钟的部件可以实现 `ClockedElement`。跨器件的作用由电路注册的 `Interaction` 展开成带来源记录的元件。见 [自定义非线性元件测试](packages/solver/tests/ports.rs) 和 [四端口中周](packages/elements/src/radio/if_transformer.rs)。

## 计算与显示

- 每次装配使用[本地接线和物理输入](apps/am-bench/fixtures/README.md)。磁棒为 Φ10 × 200 mm，初次级 63∶14 匝。830 孔面包板外形为 166 × 55 mm。导体几何参与静电计算，回路互感使用所选布局的几何积分表。工作台支持预定义的布局与测点组合，暂不支持任意拖动导体后重建磁场或按新地点重算地面传播。
- [采集](apps/am-bench/src/capture.rs) 按 200 MS/s 计算，每块 50,000 点，覆盖 250 μs。接入探头会改变负载。ADC 采样、回踢、行驱动和供电一起参与计算。首块先试算负载，后续块使用上一块的负载更新。示波器为 320 × 240，电源为 160 × 80。
- 浏览器以可观察的速度回扫已解出的 ADC 记录，Rust 继续计算光栅与液晶透光率。停留在示波器近景时，Worker 串行续算下一块。采集速度慢于实时时钟。电源画面随采集结果更新。
- [试听](apps/am-bench/src/audio.rs) 使用同一接法和器件方程，独立按 8.192 MHz 计算长时程响应。电源开关在这条路径使用谐波模型。耳机模型输出声压，降采样至 16 kHz。默认片段长 4.096 秒，换件后按需计算 2.048 秒。播放时每段按峰值归一化，听起来的响度不能作为真实耳机音量的依据。
- 六套默认接法的首块与试听由本仓库的原生 Rust 在构建时计算。文件保存在 `target/am-records`，按源码、接线、依赖、节目和输出内容校验后打入 HTML。换件、换测点或拔线会撤销上一次计算，清空过期画面，再由浏览器中的 Rust/WASM 求解。
- 数值回归检查迁移一致性。器件批次、室内场强、走线及仪器参数尚未经过实物校准。仿真可用于比较接法，不能据此断言实物一定能收到目标台。

## 构建与验证

使用 rustup 安装 [固定的 Rust 工具链](rust-toolchain.toml) 和 wasm32 目标。JavaScript 依赖由本目录的 `package-lock.json` 锁定。首次安装需要获得依赖，安装后构建和打开程序均可离线完成。第一次生成全部开机记录会花几分钟，单独修改浏览器界面可复用校验通过的记录。

```sh
npm ci
./build.sh
cargo fmt --all --check
npm test
npm run regression
npm run browser
```

浏览器验收默认使用 macOS 上的 Chrome，可以通过 `CHROME` 指定可执行文件。测试将 HTML 复制到临时目录，断网检查触屏布局、操作、屏幕变化、音频和换件后的新求解。桌面、竖屏和示波器近景截图分别保存为 `dist/desktop.png`、`dist/portrait.png` 和 `dist/scope.png`。触屏尺寸由浏览器模拟，尚未在手机真机验收。

```sh
./apps/divider/build.sh
node apps/divider/tests/offline.mjs
cargo run --locked --release -p am-bench --example solve -- 0 1 2 3 4 5
```

[参考数值](apps/am-bench/tests/reference/README.md) 仅供测试，构建和运行均不读这些文件。[原始设计稿](PLAN.md) 保留当时的决策背景。工作区内的节目是本地仿真输入，未确认公开分发授权。README 使用的工作台截图保存在 `docs/images/`，构建产物和测试截图保存在 `dist/`，不提交到 Git。
