# nes-emu — 用 Rust 从零写的 NES 模拟器

一个为学习计算机系统底层而做的 NES（红白机）模拟器。目标不是"完美的模拟器"，而是**通过实现它来理解 CPU、总线、图形、中断这些计算机系统的核心概念**。

## ✨ 成果

- 🎮 能跑《超级马里奥》，能用键盘操作角色
- 🧪 通过 nestest CPU 测试（151 条官方指令全部正确）
- 🖼️ 真实游戏循环 + minifb 窗口显示
- 📦 ~2700 行 Rust 代码，零外部测试框架依赖

## 🎯 已实现

| 模块 | 内容 |
|------|------|
| **CPU (6502)** | 151 条官方指令、9 种寻址模式、NMI 中断、nestest 通过 |
| **Bus** | 64KB 地址映射、RAM 镜像、ROM 映射、PPU/APU/手柄路由 |
| **PPU** | 寄存器读写、时钟驱动（scanline/cycle）、图块解码（bitplane）、背景渲染（Name Table + Attribute Table）、精灵渲染、Sprite 0 hit、VBlank/NMI |
| **ROM** | iNES 格式解析（header + PRG ROM + CHR ROM） |
| **输入** | 手柄移位寄存器、OAM DMA ($4014) |
| **图形** | minifb 窗口、RGB framebuffer、键盘到手柄映射 |

## ⚠️ 未实现（已知妥协）

- **滚动**（v/t 寄存器，PPU 最复杂的部分）
- 8×16 精灵、精灵翻转/优先级
- Mapper（只支持 mapper 0 / NROM）
- APU（音频）
- 未文档化指令

## 🚀 用法

### 环境

需要 Nix + direnv（项目自带 `flake.nix`）。

```bash
direnv allow          # 首次进入
```

### 运行

```bash
cargo run -- test     # 跑 CPU/PPU 单元测试
cargo run -- view     # 开窗口跑马里奥
cargo run -- diag     # 无窗口诊断（快速跑 1000 帧看 CPU 状态）
```

或者用启动脚本（自动禁用 fcitx 输入法，避免 minifb 的 XIM 问题）：

```bash
./run.sh
```

### 操作

| 键盘 | NES 手柄 |
|------|----------|
| `Z` | A |
| `X` | B |
| `Enter` | Start |
| `Left Shift` | Select |
| `↑↓←→` | 十字键 |
| `ESC` | 退出 |

## 📚 学习资源

实现过程中主要参考：

- [NESDev Wiki](https://www.nesdev.org/wiki/) — 权威硬件规范
- [6502 Instruction Reference](https://www.nesdev.org/obelisk-6502-guide/) — 指令集详解
- [nestest ROM](https://www.nesdev.org/wiki/Emulator_tests) — CPU 行为测试

## 🗂️ 项目结构

```
src/
├── main.rs    # 入口、测试、游戏循环、minifb 窗口
├── cpu.rs     # 6502 CPU（151 条指令 + NMI）
├── ppu.rs     # PPU 图形处理器（渲染 + 时钟 + Sprite 0）
├── bus.rs     # 总线（地址映射 + 手柄 + OAM DMA）
└── rom.rs     # iNES ROM 解析
ROMs/          # 测试 ROM（.gitignore）
```

## 💡 学到了什么

这个项目教会我的核心概念（都能迁移到其他领域）：

- **CPU 的本质**：取指-解码-执行循环、寻址模式、标志位
- **计算机架构**：总线、地址映射、镜像、中断
- **数据编码**：bitplane 压缩、调色板系统
- **实时系统**：时钟同步、帧缓冲、游戏循环
- **Rust 工程**：借用检查器、模块系统、状态机设计
