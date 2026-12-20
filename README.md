# Circuit

Circuit 是一个用 Rust 编写的电路求解系统。我用它模拟了六个电台和一台中波 AM 收音机，研究磁棒天线的朝向、跳线间的寄生电容和线圈间的磁耦合如何影响弱台接收。即使在中频放大级，布线也可能影响稳定性。我想通过仿真比较直放、再生和超外差，找出各自的局限和关键元件，挑出值得搭建的方案，并在现实中把它搭建出来。

![中波 AM 收音机仿真工作台](docs/images/am-bench.webp)

## 架构

```text
Circuit（电路）──→ Solver（求解器）──→ View（视图）
├── Element      元件与子电路
└── Interaction  电场耦合 → 寄生电容，磁场耦合 → 互感
```

电路可以封装成元件。通过 [Element](packages/core/src/element.rs) 和 [Interaction](packages/core/src/interaction.rs) 接口，通常无需修改求解器就能添加元件和交互。未来也可以扩展成更通用的物理模拟器。

## 目录

| 目录 | 内容 |
| --- | --- |
| [packages/core](packages/core/src) | 元件、电路和交互接口 |
| [packages/elements](packages/elements/src) | 电阻、电容、电感、引线、S9018 三极管、2AP10 检波管、中周、混频器、耳机、ADC 和液晶屏 |
| [packages/solver](packages/solver/src) | 直流工作点、交流响应和非线性瞬态求解 |
| [packages/view](packages/view) | 3D 视角、材质和屏幕显示 |
| [apps/am-bench](apps/am-bench) | 电台、磁棒天线、直放／再生／超外差接收机、示波器和电源 |
| [apps/divider](apps/divider) | 分压器示例，用来测试换件和插拔 |

## 运行

执行 `npm ci && ./build.sh`，用浏览器打开 `dist/am-bench.html`。默认按[实物接线](apps/am-bench/calibration/s9018/README.md)运行两级 S9018 直放，接入 2AP10 检波器和快充供电的 DP100。10× 探头直钩 Q2.C，点底栏测点可切换到检波输出。

点示波器放大，按 **FFT**（F）切换时域和频谱，按 **SPAN**（S）切换频段。点频谱可读取频率和电压。[实测与仿真对照](apps/am-bench/calibration/s9018/detector/README.md)记录了电源干扰如何传到检波输出。

执行 `./build.sh --compare` 可另行生成直放、再生和超外差对比页 `dist/am-comparison.html`。
