// 总线 (Bus) — CPU 和外设之间的地址路由器
//
// NES 的 64KB 地址空间不是一整块内存，而是按地址范围路由到不同设备：
//
//   $0000-$07FF   内部 RAM (2KB，物理上只有这块)
//   $0800-$1FFF   ↑ 的镜像 (重复 3 次)
//   $2000-$2007   PPU 寄存器
//   $2008-$3FFF   ↑ 的镜像 (每 8 字节重复)
//   $4000-$4017   APU + 手柄
//   $4018-$5FFF   扩展区 (通常不用)
//   $6000-$7FFF   卡带 SRAM (电池存档，不是所有卡带都有)
//   $8000-$FFFF   PRG ROM (卡带代码)

use crate::rom::{Mirroring, Rom};
use crate::ppu::Ppu;

pub struct Bus {
    /// 内部 RAM，只有 2KB（$800 字节）
    /// $0000-$07FF 的读写会落到这里，$0800-$1FFF 会镜像到这里
    pub ram: [u8; 0x800],

    /// PRG ROM 数据（从卡带加载的代码）
    /// 映射到 $8000-$FFFF
    pub prg_rom: Vec<u8>,

    /// PPU 图形处理器
    pub ppu: Ppu,

    // ============================================================
    // 手柄输入
    // ============================================================
    /// 手柄 1 当前按键状态（一个字节装 8 个按键）
    /// bit: 7=右 6=左 5=下 4=上 3=Start 2=Select 1=B 0=A
    /// 1 = 按下, 0 = 没按
    pub joypad1_state: u8,
    /// 手柄锁存信号（写 $4016 bit1 控制锁存/移位）
    pub joypad_strobe: bool,
    /// 移位寄存器：读 $4016 时从这里吐出按键状态
    pub joypad_shift: u8,
}

impl Bus {
    pub fn new() -> Self {
        Self {
            ram: [0; 0x800],
            prg_rom: Vec::new(),
            ppu: Ppu::new(),
            joypad1_state: 0,
            joypad_strobe: false,
            joypad_shift: 0,
        }
    }

    /// 从总线加载一个 ROM，把 PRG ROM 和 CHR ROM 分别装进对应位置
    pub fn load_rom(&mut self, rom: Rom) {
        self.prg_rom = rom.prg_rom;
        self.ppu.load_chr_rom(rom.chr_rom);
        self.ppu.mirroring_vertical = rom.mirroring == Mirroring::Vertical;
    }

    // ============================================================
    // 读写接口 — CPU 通过这两个方法和世界交互
    // ============================================================

    pub fn read_byte(&mut self, addr: u16) -> u8 {
        match addr {
            // $0000-$1FFF: 2KB RAM + 镜像
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize],

            // $2000-$3FFF: PPU 寄存器（每 8 字节重复镜像）
            0x2000..=0x3FFF => self.ppu.read_register(addr),

            // $4016: 手柄 1
            0x4016 => {
                // 吐出移位寄存器的 bit0，然后右移一位
                let bit = self.joypad_shift & 1;
                self.joypad_shift >>= 1;
                bit
            }

            // $8000-$FFFF: PRG ROM
            0x8000..=0xFFFF => {
                let index = (addr as usize - 0x8000) % self.prg_rom.len();
                self.prg_rom[index]
            }

            // 其他范围暂时返回 0
            _ => 0,
        }
    }

    pub fn write_byte(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize] = val,

            0x2000..=0x3FFF => self.ppu.write_register(addr, val),

            // $4016: 手柄锁存信号
            0x4016 => {
                let new_strobe = val & 0x01 != 0;
                // strobe 从 0→1 或持续为 1 时，把当前按键状态装入移位寄存器
                // 真实硬件在 strobe=1 时持续重新装载；我们简化为：strobe 切换时装载
                if new_strobe {
                    self.joypad_shift = self.joypad1_state;
                }
                self.joypad_strobe = new_strobe;
            }

            // $4017: 手柄 2 锁存（暂不实现）
            0x4017 => {}

            // $4014: OAM DMA — 把内存 $xx00-$xxFF 的 256 字节复制到 OAM
            // val 是高 8 位，例如写 $02 表示从 $0200 复制
            0x4014 => {
                let base = (val as u16) << 8;
                for i in 0..256u16 {
                    let b = self.ram[((base + i) & 0x07FF) as usize];
                    self.ppu.oam[i as usize] = b;
                }
                self.ppu.oam_addr = 0;
            }

            // $8000-$FFFF: ROM 只读，写入无意义（开发期 panic 帮助调试）
            0x8000..=0xFFFF => {
                panic!("试图写入只读 ROM 地址: ${:04X}", addr);
            }

            _ => {}
        }
    }

    // ============================================================
    // 手柄辅助方法（保留供未来使用）
    // ============================================================

    /// 按下某个按键（bit 掩码，见 JOYPAD_* 常量）
    #[allow(dead_code)]
    pub fn joypad_press(&mut self, button: u8) {
        self.joypad1_state |= button;
    }

    /// 松开某个按键
    #[allow(dead_code)]
    pub fn joypad_release(&mut self, button: u8) {
        self.joypad1_state &= !button;
    }
}

// 手柄按键位掩码常量
// bit: 7=右 6=左 5=下 4=上 3=Start 2=Select 1=B 0=A
pub const JOYPAD_A: u8 = 0b0000_0001;
pub const JOYPAD_B: u8 = 0b0000_0010;
pub const JOYPAD_SELECT: u8 = 0b0000_0100;
pub const JOYPAD_START: u8 = 0b0000_1000;
pub const JOYPAD_UP: u8 = 0b0001_0000;
pub const JOYPAD_DOWN: u8 = 0b0010_0000;
pub const JOYPAD_LEFT: u8 = 0b0100_0000;
pub const JOYPAD_RIGHT: u8 = 0b1000_0000;
