// PPU (Picture Processing Unit) — NES 的图形芯片 (Ricoh 2C02)
//
// PPU 和 CPU 是两颗独立的芯片，同时工作：
//   - CPU 跑游戏逻辑（每秒 ~1.8M 个周期）
//   - PPU 画画面    （每秒 60 帧，每帧 ~341×262 个 PPU 周期）
//
// CPU 不能直接访问 PPU 的内存，只能通过 8 个寄存器 ($2000-$2007) 遥控。
// 这 8 个寄存器是「控制面板」，不是内存——它们各自有专门的字段。

// ============================================================
// NES 系统调色板 — 64 种固定颜色 (NTSC)
// 每个颜色是 [R, G, B]，参考 https://www.nesdev.org/wiki/PPU_palettes
// 这里用的是广泛使用的 2C02 标准配色表
// ============================================================
pub const SYSTEM_PALETTE: [[u8; 3]; 64] = [
    [124, 124, 124], [0, 0, 252], [0, 0, 188], [68, 40, 188],
    [148, 0, 132], [168, 0, 32], [168, 16, 0], [136, 20, 0],
    [80, 48, 0], [0, 120, 0], [0, 104, 0], [0, 88, 0],
    [0, 64, 88], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [188, 188, 188], [0, 120, 248], [0, 88, 248], [104, 68, 252],
    [216, 0, 204], [228, 0, 88], [248, 56, 0], [228, 92, 16],
    [172, 124, 0], [0, 184, 0], [0, 168, 0], [0, 168, 68],
    [0, 136, 136], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [248, 248, 248], [60, 188, 252], [104, 136, 252], [152, 120, 248],
    [248, 120, 248], [248, 88, 152], [248, 120, 88], [252, 160, 68],
    [248, 184, 0], [184, 248, 24], [88, 216, 84], [88, 248, 152],
    [0, 232, 216], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [252, 252, 252], [164, 228, 252], [184, 184, 248], [216, 184, 248],
    [248, 184, 248], [248, 164, 192], [240, 208, 176], [252, 224, 168],
    [248, 216, 120], [216, 248, 120], [184, 248, 184], [184, 248, 216],
    [0, 252, 252], [0, 0, 0], [0, 0, 0], [0, 0, 0],
];

// ============================================================
// 寄存器位掩码常量
// ============================================================

// PPUCTRL ($2000) 各位含义
const CTRL_NMI: u8 = 0b1000_0000; // bit7: VBlank 时触发 NMI 中断
#[allow(dead_code)] const CTRL_SLAVE: u8 = 0b0100_0000; // bit6: (不用，手柄扩展)
#[allow(dead_code)] const CTRL_SPRITE_SIZE: u8 = 0b0010_0000; // bit5: 0=8x8精灵, 1=8x16精灵
#[allow(dead_code)] const CTRL_BG_TABLE: u8 = 0b0001_0000; // bit4: 背景 tile 来源 (0=$0000, 1=$1000)
#[allow(dead_code)] const CTRL_SPRITE_TABLE: u8 = 0b0000_1000; // bit3: 精灵 tile 来源 (0=$0000, 1=$1000)
const CTRL_INCREMENT: u8 = 0b0000_0100; // bit2: $2007 地址自增 (0=+1, 1=+32)
#[allow(dead_code)] const CTRL_NAMETABLE: u8 = 0b0000_0011; // bit1-0: 基础命名表 (0-3)

// ============================================================
// PPU 每个周期发生的事件
// ============================================================
#[derive(Default, Clone, Copy)]
pub struct StepResult {
    /// 是否在这一周期触发了 NMI 中断（CPU 应当响应）
    pub nmi: bool,
    /// 是否在这一周期完成了一帧（scanline 回到 0）
    pub frame_complete: bool,
}

// PPUSTATUS ($2002) 各位含义
const STATUS_VBLANK: u8 = 0b1000_0000; // bit7: 正在 VBlank
const STATUS_SPRITE0: u8 = 0b0100_0000; // bit6: sprite 0 命中
#[allow(dead_code)] const STATUS_OVERFLOW: u8 = 0b0010_0000; // bit5: sprite 溢出 (>8 个/行)

pub struct Ppu {
    // ============================================================
    // 内存（PPU 自己的地址空间）
    // ============================================================

    /// VRAM: 两个命名表（背景布局），每个 1KB，共 2KB
    /// NES 有 4 个命名表的"位置"，但物理 VRAM 只有 2KB，
    /// 另外两个靠镜像或卡带映射实现。
    pub vram: [u8; 0x800],

    /// OAM: 精灵属性表，256 字节（64 个精灵 × 4 字节）
    pub oam: [u8; 0x100],

    /// 调色板 RAM，32 字节（背景 16 + 精灵 16）
    pub palette: [u8; 0x20],

    /// CHR ROM: 图块像素数据（来自卡带）
    /// 大小可能是 8KB 或 0（CHR RAM 的情况）
    pub chr_rom: Vec<u8>,

    // ============================================================
    // 寄存器（8 个，对应 $2000-$2007）
    // ============================================================
    pub ctrl: u8, // $2000 PPUCTRL
    pub mask: u8, // $2001 PPUMASK
    pub status: u8, // $2002 PPUSTATUS
    pub oam_addr: u8, // $2003 OAMADDR
    // $2004 OAMDATA 没有独立字段，直接读写 oam[oam_addr]
    pub scroll: u8, // $2005 PPUSCROLL（暂存，复杂，后面处理）
    // $2006 PPUADDR 暂存，见下方 addr/addr_latch
    // $2007 PPUDATA 没有独立字段，直接读写 vram

    // ============================================================
    // $2006/$2007 读写用的内部状态
    // ============================================================
    // PPU 地址寄存器 (v): 当前要访问的 PPU 内存地址
    // 14 位 (范围 $0000-$3FFF)，用 u16 存
    pub addr: u16,
    // 地址锁存：$2006 第一次写高字节，第二次写低字节
    // true = 下次写 $2006 是高字节
    pub addr_latch: bool,

    /// 镜像模式（水平/垂直），决定命名表如何镜像
    pub mirroring_vertical: bool,

    // ============================================================
    // 时钟状态
    // ============================================================
    /// 当前扫描线 (0-261)
    pub scanline: u16,
    /// 当前扫描线内的周期 (0-340)
    pub cycle: u16,
    /// 本帧是否已触发 NMI（防止同一帧重复触发）
    pub nmi_triggered: bool,
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            vram: [0; 0x800],
            oam: [0; 0x100],
            palette: [0; 0x20],
            chr_rom: Vec::new(),
            ctrl: 0,
            mask: 0,
            status: 0,
            oam_addr: 0,
            scroll: 0,
            addr: 0,
            addr_latch: false,
            mirroring_vertical: false,
            scanline: 0,
            cycle: 0,
            nmi_triggered: false,
        }
    }

    /// 从卡带加载 CHR ROM
    pub fn load_chr_rom(&mut self, chr: Vec<u8>) {
        self.chr_rom = chr;
    }

    // ============================================================
    // 寄存器读写接口 — CPU 通过 $2000-$2007 访问 PPU
    // ============================================================

    /// CPU 读 PPU 寄存器
    pub fn read_register(&mut self, addr: u16) -> u8 {
        match addr & 0x0007 {
            0 => 0,  // $2000 ctrl 只写
            1 => 0,  // $2001 mask 只写
            2 => {
                // VBlank 表示 PPU 画完，告知 CPU，CPU 读取以后要重置
                // addr_latch 重置是为了防止中断导致高低字节错位
                let s = self.status;
                self.status &= !STATUS_VBLANK;
                self.addr_latch = false;
                s
            }
            3 => 0,  // $2003 oam_addr 只写
            4 => self.oam[self.oam_addr as usize],  // $2004 OAMDATA
            5 => 0,  // $2005 scroll 只写
            6 => 0,  // $2006 addr 只写
            // $2007 PPUDATA：读 PPU 内存，地址自增
            // 注意：真实硬件有「读缓冲」机制，第一次读返回旧缓冲值
            // 简化版先直接读（后面做精确模拟时再处理缓冲）
            7 => {
                let data = self.read_vram(self.addr);
                self.increment_addr();
                data
            }
            _ => unreachable!(),
        }
    }

    /// CPU 写 PPU 寄存器
    pub fn write_register(&mut self, addr: u16, val: u8) {
        match addr & 0x0007 {
            0 => self.ctrl = val,      // $2000
            1 => self.mask = val,      // $2001
            2 => {}                    // $2002 status 只读
            3 => self.oam_addr = val,  // $2003
            4 => {                     // $2004 OAMDATA
                self.oam[self.oam_addr as usize] = val;
                self.oam_addr = self.oam_addr.wrapping_add(1);
            }
            5 => self.scroll = val,    // $2005 scroll（复杂，后面处理）
            6 => {                     // $2006 PPUADDR — 两次写
                if self.addr_latch {
                    self.addr = (self.addr & 0xFF00) | (val as u16);
                } else {
                    self.addr = (self.addr & 0x00FF) | ((val as u16) << 8);
                }
                self.addr_latch = !self.addr_latch;
            }
            7 => {                     // $2007 PPUDATA
                self.write_vram(self.addr, val);
                self.increment_addr();
            }
            _ => {}
        }
    }

    /// $2007 读写后，addr 自增（+1 或 +32，由 ctrl 决定）
    fn increment_addr(&mut self) {
        if self.ctrl & CTRL_INCREMENT != 0 {
            self.addr = self.addr.wrapping_add(32);
        } else {
            self.addr = self.addr.wrapping_add(1);
        }
    }

    // ============================================================
    // 时钟驱动 — PPU 每次调用走 1 个 PPU 周期
    // ============================================================

    /// 推进 1 个 PPU 周期。
    /// 返回这一刻发生的事件（NMI / 帧完成）。
    pub fn step(&mut self) -> StepResult {
        let mut result = StepResult::default();

        self.cycle += 1;

        // 进入 scanline 241 的第一个周期 → 设置 VBlank，清除 sprite 0 hit
        if self.scanline == 241 && self.cycle == 1 {
            self.status |= STATUS_VBLANK;
            // VBlank 开始时清除 sprite 0 hit（真实硬件在 pre-render 清，这里近似）
            self.status &= !STATUS_SPRITE0;
            // 如果游戏开启了 NMI（PPUCTRL bit7），触发它
            if self.ctrl & CTRL_NMI != 0 {
                self.nmi_triggered = true;
                result.nmi = true;
            }
        }

        // 一条扫描线走完 (341 周期)
        if self.cycle >= 341 {
            self.cycle = 0;
            self.scanline += 1;

            // 新的一帧（scanline 从 261 回到 0）
            if self.scanline >= 262 {
                self.scanline = 0;
                self.nmi_triggered = false;
                // pre-render scanline 末尾：清除 VBlank 标志
                self.status &= !STATUS_VBLANK;
                result.frame_complete = true;
            }
        }

        result
    }

    // ============================================================
    // PPU 内存读写（通过 $2006 设地址 + $2007 读写数据）
    // ============================================================

    /// 读 PPU 内部内存（vram / chr / palette）
    /// addr 范围 $0000-$3FFF
    fn read_vram(&self, addr: u16) -> u8 {
        let addr = addr & 0x3FFF; // 镜像到 $0000-$3FFF
        match addr {
            // $0000-$1FFF: CHR ROM (图块数据)
            0x0000..=0x1FFF => {
                if self.chr_rom.is_empty() {
                    0
                } else {
                    self.chr_rom[(addr as usize) % self.chr_rom.len()]
                }
            }
            // $2000-$3EFF: VRAM (命名表)，需要处理镜像
            0x2000..=0x3EFF => self.vram[self.mirror_nametable(addr) as usize],
            // $3F00-$3FFF: 调色板 RAM
            0x3F00..=0x3FFF => {
                // 调色板地址镜像：每 16 字节一组，$3F10/$3F14/... 镜像到 $3F00/$3F04/...
                let pal_addr = addr & 0x1F;
                // 特殊镜像：$3F10/$3F14/$3F18/$3F1C → $3F00/$3F04/$3F08/$3F0C
                let pal_addr = if pal_addr >= 0x10 && pal_addr & 0x03 == 0 {
                    pal_addr - 0x10
                } else {
                    pal_addr
                };
                self.palette[pal_addr as usize]
            }
            _ => 0,
        }
    }

    /// 写 PPU 内部内存
    fn write_vram(&mut self, addr: u16, val: u8) {
        let addr = addr & 0x3FFF;
        match addr {
            0x0000..=0x1FFF => {
                // CHR ROM 通常只读（CHR RAM 的情况后面再处理）
            }
            0x2000..=0x3EFF => {
                let idx = self.mirror_nametable(addr) as usize;
                self.vram[idx] = val;
            }
            0x3F00..=0x3FFF => {
                let pal_addr = addr & 0x1F;
                let pal_addr = if pal_addr >= 0x10 && pal_addr & 0x03 == 0 {
                    pal_addr - 0x10
                } else {
                    pal_addr
                };
                self.palette[pal_addr as usize] = val;
            }
            _ => {}
        }
    }

    /// 把命名表地址镜像到物理 VRAM 的 2KB 内
    /// 水平镜像: $2000/$2400 共用, $2800/$2C00 共用
    /// 垂直镜像: $2000/$2800 共用, $2400/$2C00 共用
    pub fn mirror_nametable_public(&self, addr: u16) -> u16 {
        self.mirror_nametable(addr)
    }

    fn mirror_nametable(&self, addr: u16) -> u16 {
        let vram_addr = addr & 0x0FFF; // 去掉高位，得到 $0000-$0FFF
        // 物理 VRAM 只有 2KB ($0000-$07FF)，需要再镜像一次
        if self.mirroring_vertical {
            vram_addr & 0x07FF // 垂直：每 2KB 一组
        } else {
            (vram_addr & 0x03FF) | ((vram_addr >> 1) & 0x0400) // 水平：复杂的位运算
        }
    }

    /// 渲染单个图块为 8×8 RGB 像素
    /// - tile_id: 图块编号 (0-255)
    /// - palette_group: 用第几组背景调色板 (0-3)
    /// 返回: 64 个像素，每个是 [R, G, B]
    pub fn render_tile(&self, tile_id: u8, palette_group: u8) -> [[u8; 3]; 64] {
        let mut pixels = [[0u8; 3]; 64];

        // 如果没有 CHR ROM（CHR RAM 情况），返回全黑
        if self.chr_rom.is_empty() {
            return pixels;
        }

        // 1. 算出这个 tile 在 CHR ROM 里的偏移
        //    每个 tile 占 16 字节，所以偏移 = tile_id * 16
        let tile_offset = (tile_id as usize) * 16;
    
        // 2. 遍历 8 行 (y = 0..8)
        for y in 0..8 {
            // 3. 从两个 bitplane 读出第 y 行的两个字节
            //    plane0_byte = chr_rom[tile_offset + y]       (低位)
            //    plane1_byte = chr_rom[tile_offset + y + 8]   (高位)
            let plane0 = self.chr_rom[tile_offset + y];
            let plane1 = self.chr_rom[tile_offset + y + 8];
    
            // 4. 遍历 8 列 (x = 0..8)
            for x in 0..8 {
                // 5. 第 x 个像素对应第 (7-x) 个 bit 位
                let bit = 7 - x;
    
                // 6. 拼出 2 位颜色索引
                //    要取的是第 x 个像素对应的那一位，不是整个字节
                let bit0 = (plane0 >> bit) & 1;
                let bit1 = (plane1 >> bit) & 1;
                let color_index = (bit1 << 1) | bit0;
    
                // 7. 查 palette RAM 拿系统颜色编号
                //    背景 palette 起始地址 = $3F00
                //    第 palette_group 组、第 color_index 色 = $3F00 + palette_group*4 + color_index
                let palette_addr = 0x3F00 + (palette_group as u16) * 4 + color_index as u16;
                let system_color = self.read_vram(palette_addr);
    
                // 8. 用系统颜色编号查 SYSTEM_PALETTE 拿 RGB
                pixels[y * 8 + x] = SYSTEM_PALETTE[system_color as usize];
            }
        }
    
        pixels
    }

    /// 渲染整张背景到一个像素缓冲区（旧版，写死用 $0000 表）
    /// 保留供旧测试使用
    pub fn render_background(&self, name_table_base: u16) -> [[u8; 3]; 256 * 240] {
        let mut framebuffer = [[0u8; 3]; 256 * 240];
    
        // 遍历屏幕 256*240 个像素
        for y in 0..240 {
            for x in 0..256 {
                // 1. 算出 tile 网格坐标
                let tile_col = x / 8;
                let tile_row = y / 8;
    
                // 2. 从 name table 读 tile 编号
                //    必须用 read_vram，它会处理 $2000-$2FFF 到 2KB 物理内存的镜像
                //    name_table_base 是 $2000/$2400/$2800/$2C00 之一
                let nt_addr = name_table_base + tile_row as u16 * 32 + tile_col as u16;
                let tile_id = self.read_vram(nt_addr);
    
                // 3. 从 attribute table 读调色板组
                //    按 16x16 网格，每 4x4 tile 共用一个 attribute byte
                let attr_col = tile_col / 4;
                let attr_row = tile_row / 4;
                let attr_addr = name_table_base + 0x03C0 + attr_row as u16 * 8 + attr_col as u16;
                let attr_byte = self.read_vram(attr_addr);
    
                // 4. 从 attribute byte 里取出这 2 位
                //    根据 tile 在 32x32 区域里的象限
                let quad = ((tile_row % 4) / 2) * 2 + ((tile_col % 4) / 2);
                let shift = quad * 2;
                let palette_group = (attr_byte >> shift) & 0b11;
    
                // 5. 用 render_tile 拿到 8x8 像素
                let tile_pixels = self.render_tile(tile_id, palette_group);
    
                // 6. 取出 (x,y) 对应的那个像素
                let local_x = x % 8;
                let local_y = y % 8;
                let pixel = tile_pixels[local_y * 8 + local_x];
    
                framebuffer[y * 256 + x] = pixel;
            }
        }
    
        framebuffer
    }

    // ============================================================
    // 精灵渲染 — 把 OAM 里的 64 个精灵画到 framebuffer 上
    // ============================================================

    /// 渲染精灵到 framebuffer（覆盖在背景之上）
    ///
    /// - framebuffer: 已经画好背景的像素缓冲区，精灵会覆盖在上面
    /// - sprite_height: 8 或 16（由 PPUCTRL bit5 决定）
    ///
    /// 简化版：不处理翻转、优先级，只画不透明像素
    pub fn render_sprites(&self, framebuffer: &mut [[u8; 3]; 256 * 240], _sprite_height: u8) {
        // 遍历 OAM 里的 64 个精灵
        // 每个 sprite 在 OAM 里占 4 字节，从 sprite_index * 4 开始
        for sprite_index in 0..64 {
            let base = sprite_index * 4;

            // 1. 读出这个 sprite 的 4 字节属性
            let byte0 = self.oam[base + 0]; // Y 坐标
            let byte1 = self.oam[base + 1]; // tile 编号
            let byte2 = self.oam[base + 2]; // 属性
            let byte3 = self.oam[base + 3]; // X 坐标

            // 2. 计算屏幕坐标
            //    Y 要 +1（NES 的精灵 Y 有 1 像素偏移）
            //    X 直接用
            //    用 u16 存，避免加法溢出（后面有边界检查）
            let sprite_x = byte3 as u16;
            let sprite_y = byte0 as u16 + 1;

            // 3. 取出调色板组编号（byte2 的 bit1-0）
            let palette_group = byte2 & 0b0000_0011;

            // 4. 遍历 tile 的每个像素 (8×8)
            //    （简化版：先只支持 8×8 精灵，8×16 暂不处理）
            let tile_offset = byte1 as usize * 16;

            for row in 0..8u16 {
                for col in 0..8u16 {
                    // 5. 解码这个像素的 color_index（和背景 tile 一样的位运算）
                    //    边界检查：tile_offset + row + 8 不能超过 CHR ROM
                    if tile_offset + row as usize + 8 >= self.chr_rom.len() {
                        continue;
                    }
                    let plane0 = self.chr_rom[tile_offset + row as usize];
                    let plane1 = self.chr_rom[tile_offset + row as usize + 8];
                    let bit = 7 - col;
                    let bit0 = (plane0 >> bit) & 1;
                    let bit1 = (plane1 >> bit) & 1;
                    let color_index = (bit1 << 1) | bit0;

                    // 6. color_index == 0 是透明的，不画
                    if color_index == 0 {
                        continue;
                    }

                    // 7. 计算屏幕坐标
                    let screen_x = sprite_x + col;
                    let screen_y = sprite_y + row;

                    // 8. 边界检查（精灵可能部分超出屏幕）
                    if screen_x >= 256 || screen_y >= 240 {
                        continue;
                    }

                    // 9. 查精灵调色板拿颜色
                    //    精灵调色板起始 $3F10，第 palette_group 组第 color_index 色
                    let pal_addr = 0x3F10 + palette_group as u16 * 4 + color_index as u16;
                    let system_color = self.read_vram(pal_addr) & 0x3F; // 只用低 6 位

                    // 10. 写进 framebuffer
                    framebuffer[screen_y as usize * 256 + screen_x as usize] =
                        SYSTEM_PALETTE[system_color as usize];
                }
            }
        }
    }

    /// 渲染背景，同时输出不透明掩码（供 sprite 0 hit 检测）
    pub fn render_background_with_opaque(
        &self,
        name_table_base: u16,
        pattern_table_base: u16,
    ) -> ([[u8; 3]; 256 * 240], [bool; 256 * 240]) {
        let mut framebuffer = [[0u8; 3]; 256 * 240];
        let mut opaque = [false; 256 * 240];

        for y in 0..240u16 {
            for x in 0..256u16 {
                let tile_col = x / 8;
                let tile_row = y / 8;

                // name table
                let nt_addr = name_table_base + tile_row * 32 + tile_col;
                let tile_id = self.read_vram(nt_addr);

                // attribute table
                let attr_col = tile_col / 4;
                let attr_row = tile_row / 4;
                let attr_addr = name_table_base + 0x03C0 + attr_row * 8 + attr_col;
                let attr_byte = self.read_vram(attr_addr);
                let quad = ((tile_row % 4) / 2) * 2 + ((tile_col % 4) / 2);
                let palette_group = (attr_byte >> (quad * 2)) & 0b11;

                // 解码像素
                let local_x = x % 8;
                let local_y = y % 8;
                let pixel = if self.chr_rom.is_empty() {
                    [0u8; 3]
                } else {
                    let off = pattern_table_base as usize + (tile_id as usize) * 16 + local_y as usize;
                    let plane0 = self.chr_rom[off];
                    let plane1 = self.chr_rom[off + 8];
                    let bit = 7 - local_x;
                    let bit0 = (plane0 >> bit) & 1;
                    let bit1 = (plane1 >> bit) & 1;
                    let color_index = (bit1 << 1) | bit0;
                    opaque[(y * 256 + x) as usize] = color_index != 0;
                    let pal_addr = 0x3F00 + palette_group as u16 * 4 + color_index as u16;
                    let sys_color = self.read_vram(pal_addr);
                    SYSTEM_PALETTE[sys_color as usize]
                };

                framebuffer[(y * 256 + x) as usize] = pixel;
            }
        }

        (framebuffer, opaque)
    }

    // ============================================================
    // Sprite 0 命中检测
    // ============================================================

    /// 检测 sprite 0 命中。
    ///
    /// - bg_opaque: 屏幕上哪些像素是背景的不透明像素（color_index != 0）
    /// - 返回: 是否检测到 sprite 0 与背景的不透明像素重叠
    ///
    /// 简化版：不考虑精灵优先级、不检测 clipping（前 8 像素），
    ///        只要是任意位置的不透明重叠就判定命中。
    pub fn check_sprite0_hit(&self, bg_opaque: &[bool; 256 * 240]) -> bool {
        // sprite 0 的属性
        let byte0 = self.oam[0];
        let byte1 = self.oam[1];
        let byte3 = self.oam[3];

        let sprite_x = byte3 as u16;
        let sprite_y = byte0 as u16 + 1;

        // 如果 CHR ROM 为空，无法检测
        if self.chr_rom.is_empty() {
            return false;
        }

        let tile_offset = byte1 as usize * 16;

        for row in 0..8u16 {
            for col in 0..8u16 {
                // 解码 sprite 0 这个像素是否不透明
                let plane0 = self.chr_rom[tile_offset + row as usize];
                let plane1 = self.chr_rom[tile_offset + row as usize + 8];
                let bit = 7 - col;
                let bit0 = (plane0 >> bit) & 1;
                let bit1 = (plane1 >> bit) & 1;
                let color_index = (bit1 << 1) | bit0;

                if color_index == 0 {
                    continue; // sprite 0 这里透明，跳过
                }

                // 计算屏幕坐标
                let screen_x = sprite_x + col;
                let screen_y = sprite_y + row;
                if screen_x >= 256 || screen_y >= 240 {
                    continue;
                }

                // 检查背景在同一位置是否也不透明
                if bg_opaque[(screen_y * 256 + screen_x) as usize] {
                    return true; // 命中！
                }
            }
        }

        false
    }
}
