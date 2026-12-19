# Circuit

Circuit 是一个用 Rust 编写的电路求解系统。我用它模拟了六个电台和一台中波 AM 收音机，研究磁棒天线的朝向、跳线间的寄生电容和线圈间的磁耦合如何影响弱台接收。即使在中频放大级，布线也可能影响稳定性。我想通过仿真比较直放、再生和超外差，找出各自的局限和关键元件，挑出值得搭建的方案，并在现实中把它搭建出来。

![中波 AM 收音机仿真工作台](docs/images/am-bench.png)

## 架构

```text
Circuit（电路）──→ Solver（求解器）──→ View（视图）
├── Element      元件与子电路
└── Interaction  电场耦合 → 寄生电容，磁场耦合 → 互感
```

电路可以封装成元件。通过 [Element](packages/core/src/element.rs) 和 [Interaction](packages/core/src/interaction.rs) 接口，通常无需修改求解器就能添加元件和交互。未来也可以扩展成更通用的物理模拟器。

## 运行

执行 `npm ci && ./build.sh`，然后用浏览器打开 `dist/am-bench.html`。
