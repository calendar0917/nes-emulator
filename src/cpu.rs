// 定义 cpu 结构体
// 需要的有：
// 1. 表示 6 个寄存器
// 2. 内存的地址（？）
// 3. 各个标志位的声明

// P 状态标志位定义
// 6502 状态寄存器标志位
pub const FLAG_C: u8 = 0b0000_0001; // 进位
pub const FLAG_Z: u8 = 0b0000_0010; // 零
pub const FLAG_I: u8 = 0b0000_0100; // 禁止中断
pub const FLAG_D: u8 = 0b0000_1000; // 十进制模式 (NES 中几乎不用, 但保留)
pub const FLAG_B: u8 = 0b0001_0000; // 软中断断点
pub const FLAG_U: u8 = 0b0010_0000; // 未使用，但始终为 1
pub const FLAG_V: u8 = 0b0100_0000; // 溢出
pub const FLAG_N: u8 = 0b1000_0000; // 负数

// CPU 结构体
pub struct Cpu {
    // ---- 核心寄存器
    pub pc: u16,       // 程序计数器 (16位，寻址 $0000-$FFFF)
    pub sp: u8,        // 堆栈指针 (8位，偏移量，实际地址 = 0x0100 + sp)
    
    pub a: u8,         // 累加器 (8位)
    pub x: u8,         // 变址寄存器 X (8位)
    pub y: u8,         // 变址寄存器 Y (8位)
    
    pub status: u8,    // 状态寄存器 (8位，包含上述标志位)
    
    // ---- 总线/内存 ----
    pub memory: Vec<u8>, // 正好 65536 字节
    
    // ---- 时钟 (辅助调试/精确模拟) ----
    pub cycles: u64,
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            pc: 0x0000,
            sp: 0xFD,
            a: 0x00,
            x: 0x00,
            y: 0x00,
            status: 0b0010_0100,
            memory: vec![0;0x10000],
            cycles: 0,
        }
    }

    pub fn reset(&mut self) {
        let lo = self.memory[0xFFFC] as u16;
        let hi = self.memory[0xFFFD] as u16;
        self.pc = (hi << 8) | lo;
    }
    
    // 标志位处理
    #[inline(always)]
    pub fn get_flag(&self,mask: u8) -> bool {
        (self.status & mask) != 0
    }

    #[inline(always)]
    pub fn set_flag(&mut self,mask: u8, value: bool){
        if value {
            self.status |= mask; // 置一
        } else{
            self.status &= !mask;
        }
    }

    // 内存读写
    pub fn read_byte(&self,addr: u16) -> u8{
        self.memory[addr as usize]       
    }

    pub fn write_byte(&mut self,addr: u16,value: u8){
        self.memory[addr as usize] = value;
    }

    pub fn read_word(&self,addr: u16) -> u16 {
        let lo = self.read_byte(addr) as u16;
        let hi = self.read_byte(addr.wrapping_add(1)) as u16;
        (hi << 8) | lo
    }

    // ============================================================
    // 寻址模式 — 统一返回有效地址（u16）
    // ============================================================

    /// 立即数：操作数在 PC+1，PC += 2
    pub fn addr_immediate(&mut self) -> u16 {
        let addr = self.pc.wrapping_add(1);
        self.pc = self.pc.wrapping_add(2);
        addr
    }

    /// 零页：PC+1 处是 8 位零页地址（$0000-$00FF），PC += 2
    pub fn addr_zero_page(&mut self) -> u16 {
        let addr = self.read_byte(self.pc.wrapping_add(1)) as u16;
        self.pc = self.pc.wrapping_add(2);
        addr
    }

    /// 零页,X：PC+1 处是零页基址，加 X 后回绕在零页内，PC += 2
    pub fn addr_zero_page_x(&mut self) -> u16 {
        let base = self.read_byte(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(2);
        base.wrapping_add(self.x) as u16
    }

    /// 零页,Y：PC+1 处是零页基址，加 Y 后回绕在零页内，PC += 2
    pub fn addr_zero_page_y(&mut self) -> u16 {
        let base = self.read_byte(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(2);
        base.wrapping_add(self.y) as u16
    }

    /// 绝对：PC+1/PC+2 是 16 位地址（小端），PC += 3
    pub fn addr_absolute(&mut self) -> u16 {
        let addr = self.read_word(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(3);
        addr
    }

    /// 绝对,X：绝对地址 + X，PC += 3
    pub fn addr_absolute_x(&mut self) -> u16 {
        let base = self.read_word(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(3);
        base.wrapping_add(self.x as u16)
    }

    /// 绝对,Y：绝对地址 + Y，PC += 3
    pub fn addr_absolute_y(&mut self) -> u16 {
        let base = self.read_word(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(3);
        base.wrapping_add(self.y as u16)
    }

    /// 间接,X：PC+1 是零页基址，(基址 + X) 处存 16 位指针（小端），PC += 2
    pub fn addr_indirect_x(&mut self) -> u16 {
        let base = self.read_byte(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(2);
        let ptr = base.wrapping_add(self.x) as u16;
        self.read_word(ptr)
    }

    /// 间接,Y：PC+1 是零页指针位置，读指针后 + Y，PC += 2
    pub fn addr_indirect_y(&mut self) -> u16 {
        let ptr_loc = self.read_byte(self.pc.wrapping_add(1)) as u16;
        self.pc = self.pc.wrapping_add(2);
        let base = self.read_word(ptr_loc);
        base.wrapping_add(self.y as u16)
    }

    // ============================================================
    // 标志位更新辅助
    // ============================================================

    /// 根据值更新 Z（零）和 N（负数）标志
    fn update_zn(&mut self, value: u8) {
        self.set_flag(FLAG_Z, value == 0);
        self.set_flag(FLAG_N, (value & 0x80) != 0);
    }

    fn push_byte(&mut self, val: u8) {
        let addr = 0x0100 + self.sp as u16;
        self.write_byte(addr, val);
        self.sp = self.sp.wrapping_sub(1);
    }

    fn pull_byte(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        let addr = 0x0100 + self.sp as u16;
        self.read_byte(addr)
    }

    fn push_word(&mut self, val: u16) {
        self.push_byte((val >> 8) as u8);
        self.push_byte(val as u8);
    }

    // ============================================================
    // 指令执行 — step() 每次执行一条指令
    // ============================================================

    pub fn step(&mut self) {
        let opcode = self.read_byte(self.pc);

        match opcode {
            // ====================================================
            // BRK — 软中断
            // ====================================================
            0x00 => {
                self.pc = self.pc.wrapping_add(2); // BRK 跳过签名字节
                self.push_word(self.pc);            // 压入返回地址
                self.push_byte(self.status | FLAG_B | FLAG_U); // 压入状态（B=1）
                self.set_flag(FLAG_I, true);        // 禁用中断
                self.pc = self.read_word(0xFFFE);   // 从中断向量加载 PC
                self.cycles += 7;
            }

            // ====================================================
            // LDA — Load Accumulator
            // ====================================================
            0xA9 => { let a = self.addr_immediate(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 2; }
            0xA5 => { let a = self.addr_zero_page(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 3; }
            0xB5 => { let a = self.addr_zero_page_x(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0xAD => { let a = self.addr_absolute(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0xBD => { let a = self.addr_absolute_x(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0xB9 => { let a = self.addr_absolute_y(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0xA1 => { let a = self.addr_indirect_x(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 6; }
            0xB1 => { let a = self.addr_indirect_y(); self.a = self.read_byte(a); self.update_zn(self.a); self.cycles += 5; }

            // ====================================================
            // STA — Store Accumulator
            // ====================================================
            0x85 => { let a = self.addr_zero_page(); self.write_byte(a, self.a); self.cycles += 3; }
            0x95 => { let a = self.addr_zero_page_x(); self.write_byte(a, self.a); self.cycles += 4; }
            0x8D => { let a = self.addr_absolute(); self.write_byte(a, self.a); self.cycles += 4; }
            0x9D => { let a = self.addr_absolute_x(); self.write_byte(a, self.a); self.cycles += 5; }
            0x99 => { let a = self.addr_absolute_y(); self.write_byte(a, self.a); self.cycles += 5; }
            0x81 => { let a = self.addr_indirect_x(); self.write_byte(a, self.a); self.cycles += 6; }
            0x91 => { let a = self.addr_indirect_y(); self.write_byte(a, self.a); self.cycles += 6; }

            // ====================================================
            // ORA — 逻辑或 (A = A | M)
            // ====================================================
            0x09 => { let a = self.addr_immediate(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 2; }
            0x05 => { let a = self.addr_zero_page(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 3; }
            0x15 => { let a = self.addr_zero_page_x(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x0D => { let a = self.addr_absolute(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x1D => { let a = self.addr_absolute_x(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x19 => { let a = self.addr_absolute_y(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x01 => { let a = self.addr_indirect_x(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 6; }
            0x11 => { let a = self.addr_indirect_y(); self.a |= self.read_byte(a); self.update_zn(self.a); self.cycles += 5; }

            // ====================================================
            // ASL — 算术左移
            // ====================================================
            0x0A => {
                let c = (self.a & 0x80) != 0;
                self.a <<= 1;
                self.set_flag(FLAG_C, c);
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }
            0x06 => { let a = self.addr_zero_page(); let v = self.read_byte(a); let c = (v & 0x80) != 0; let r = v << 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 5; }
            0x16 => { let a = self.addr_zero_page_x(); let v = self.read_byte(a); let c = (v & 0x80) != 0; let r = v << 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 6; }
            0x0E => { let a = self.addr_absolute(); let v = self.read_byte(a); let c = (v & 0x80) != 0; let r = v << 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 6; }
            0x1E => { let a = self.addr_absolute_x(); let v = self.read_byte(a); let c = (v & 0x80) != 0; let r = v << 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 7; }

            // ====================================================
            // PHP — 压入状态寄存器 (B=1, U=1)
            // ====================================================
            0x08 => {
                self.push_byte(self.status | FLAG_B | FLAG_U);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 3;
            }

            // ====================================================
            // BPL — 分支（结果为正,N=0）
            // ====================================================
            0x10 => { self.branch(!self.get_flag(FLAG_N)); }

            // ====================================================
            // CLC — 清除进位
            // ====================================================
            0x18 => { self.set_flag(FLAG_C, false); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            // ====================================================
            // JSR — 跳转子程序
            // ====================================================
            0x20 => {
                let target = self.read_word(self.pc.wrapping_add(1));
                self.pc = self.pc.wrapping_add(3);
                self.push_word(self.pc.wrapping_sub(1));
                self.pc = target;
                self.cycles += 6;
            }

            // ====================================================
            // AND — 逻辑与 (A = A & M)
            // ====================================================
            0x29 => { let a = self.addr_immediate(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 2; }
            0x25 => { let a = self.addr_zero_page(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 3; }
            0x35 => { let a = self.addr_zero_page_x(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x2D => { let a = self.addr_absolute(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x3D => { let a = self.addr_absolute_x(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x39 => { let a = self.addr_absolute_y(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x21 => { let a = self.addr_indirect_x(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 6; }
            0x31 => { let a = self.addr_indirect_y(); self.a &= self.read_byte(a); self.update_zn(self.a); self.cycles += 5; }

            // ====================================================
            // BIT — 位测试 (A & M → Z; bit6 → V; bit7 → N)
            // ====================================================
            0x24 => { let a = self.addr_zero_page(); let v = self.read_byte(a); self.set_flag(FLAG_Z, (self.a & v) == 0); self.set_flag(FLAG_V, (v & 0x40) != 0); self.set_flag(FLAG_N, (v & 0x80) != 0); self.cycles += 3; }
            0x2C => { let a = self.addr_absolute(); let v = self.read_byte(a); self.set_flag(FLAG_Z, (self.a & v) == 0); self.set_flag(FLAG_V, (v & 0x40) != 0); self.set_flag(FLAG_N, (v & 0x80) != 0); self.cycles += 4; }

            // ====================================================
            // ROL — 带进位左循环
            // ====================================================
            0x2A => {
                let c_in = if self.get_flag(FLAG_C) { 1 } else { 0 };
                let c_out = (self.a & 0x80) != 0;
                self.a = (self.a << 1) | c_in;
                self.set_flag(FLAG_C, c_out);
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }
            0x26 => { let a = self.addr_zero_page(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 1 } else { 0 }; let c_out = (v & 0x80) != 0; let r = (v << 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 5; }
            0x36 => { let a = self.addr_zero_page_x(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 1 } else { 0 }; let c_out = (v & 0x80) != 0; let r = (v << 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 6; }
            0x2E => { let a = self.addr_absolute(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 1 } else { 0 }; let c_out = (v & 0x80) != 0; let r = (v << 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 6; }
            0x3E => { let a = self.addr_absolute_x(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 1 } else { 0 }; let c_out = (v & 0x80) != 0; let r = (v << 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 7; }

            // ====================================================
            // PLP — 弹出状态寄存器
            // ====================================================
            0x28 => {
                self.status = self.pull_byte() | FLAG_U;
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 4;
            }

            // ====================================================
            // BMI — 分支（结果为负,N=1）
            // ====================================================
            0x30 => { self.branch(self.get_flag(FLAG_N)); }

            // ====================================================
            // SEC — 设置进位
            // ====================================================
            0x38 => { self.set_flag(FLAG_C, true); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            // ====================================================
            // RTI — 从中断返回
            // ====================================================
            0x40 => {
                self.status = self.pull_byte() | FLAG_U;
                self.pc = self.pull_byte() as u16;
                self.pc |= (self.pull_byte() as u16) << 8;
                self.cycles += 6;
            }

            // ====================================================
            // EOR — 逻辑异或 (A = A ^ M)
            // ====================================================
            0x49 => { let a = self.addr_immediate(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 2; }
            0x45 => { let a = self.addr_zero_page(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 3; }
            0x55 => { let a = self.addr_zero_page_x(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x4D => { let a = self.addr_absolute(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x5D => { let a = self.addr_absolute_x(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x59 => { let a = self.addr_absolute_y(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 4; }
            0x41 => { let a = self.addr_indirect_x(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 6; }
            0x51 => { let a = self.addr_indirect_y(); self.a ^= self.read_byte(a); self.update_zn(self.a); self.cycles += 5; }

            // ====================================================
            // LSR — 逻辑右移
            // ====================================================
            0x4A => {
                let c = (self.a & 0x01) != 0;
                self.a >>= 1;
                self.set_flag(FLAG_C, c);
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }
            0x46 => { let a = self.addr_zero_page(); let v = self.read_byte(a); let c = (v & 0x01) != 0; let r = v >> 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 5; }
            0x56 => { let a = self.addr_zero_page_x(); let v = self.read_byte(a); let c = (v & 0x01) != 0; let r = v >> 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 6; }
            0x4E => { let a = self.addr_absolute(); let v = self.read_byte(a); let c = (v & 0x01) != 0; let r = v >> 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 6; }
            0x5E => { let a = self.addr_absolute_x(); let v = self.read_byte(a); let c = (v & 0x01) != 0; let r = v >> 1; self.write_byte(a, r); self.set_flag(FLAG_C, c); self.update_zn(r); self.cycles += 7; }

            // ====================================================
            // PHA — 压入累加器
            // ====================================================
            0x48 => {
                self.push_byte(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 3;
            }

            // ====================================================
            // JMP — 无条件跳转
            // ====================================================
            0x4C => { self.pc = self.read_word(self.pc.wrapping_add(1)); self.cycles += 3; }
            0x6C => {
                // JMP 间接（注意：6502 有页边界 bug，此处实现正确行为）
                let ptr = self.read_word(self.pc.wrapping_add(1));
                self.pc = self.read_word(ptr);
                self.cycles += 5;
            }

            // ====================================================
            // BVC — 分支（溢出清除,V=0）
            // ====================================================
            0x50 => { self.branch(!self.get_flag(FLAG_V)); }

            // ====================================================
            // CLI — 清除中断禁止
            // ====================================================
            0x58 => { self.set_flag(FLAG_I, false); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            // ====================================================
            // RTS — 从子程序返回
            // ====================================================
            0x60 => {
                let lo = self.pull_byte() as u16;
                let hi = self.pull_byte() as u16;
                self.pc = (hi << 8) | lo;
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 6;
            }

            // ====================================================
            // ADC — 带进位加法 (A = A + M + C)
            // ====================================================
            0x69 => { let a = self.addr_immediate(); self.adc(a); self.cycles += 2; }
            0x65 => { let a = self.addr_zero_page(); self.adc(a); self.cycles += 3; }
            0x75 => { let a = self.addr_zero_page_x(); self.adc(a); self.cycles += 4; }
            0x6D => { let a = self.addr_absolute(); self.adc(a); self.cycles += 4; }
            0x7D => { let a = self.addr_absolute_x(); self.adc(a); self.cycles += 4; }
            0x79 => { let a = self.addr_absolute_y(); self.adc(a); self.cycles += 4; }
            0x61 => { let a = self.addr_indirect_x(); self.adc(a); self.cycles += 6; }
            0x71 => { let a = self.addr_indirect_y(); self.adc(a); self.cycles += 5; }

            // ====================================================
            // ROR — 带进位右循环
            // ====================================================
            0x6A => {
                let c_in = if self.get_flag(FLAG_C) { 0x80 } else { 0 };
                let c_out = (self.a & 0x01) != 0;
                self.a = (self.a >> 1) | c_in;
                self.set_flag(FLAG_C, c_out);
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }
            0x66 => { let a = self.addr_zero_page(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 0x80 } else { 0 }; let c_out = (v & 0x01) != 0; let r = (v >> 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 5; }
            0x76 => { let a = self.addr_zero_page_x(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 0x80 } else { 0 }; let c_out = (v & 0x01) != 0; let r = (v >> 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 6; }
            0x6E => { let a = self.addr_absolute(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 0x80 } else { 0 }; let c_out = (v & 0x01) != 0; let r = (v >> 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 6; }
            0x7E => { let a = self.addr_absolute_x(); let v = self.read_byte(a); let c_in = if self.get_flag(FLAG_C) { 0x80 } else { 0 }; let c_out = (v & 0x01) != 0; let r = (v >> 1) | c_in; self.write_byte(a, r); self.set_flag(FLAG_C, c_out); self.update_zn(r); self.cycles += 7; }

            // ====================================================
            // PLA — 弹出累加器
            // ====================================================
            0x68 => {
                self.a = self.pull_byte();
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 4;
            }

            // ====================================================
            // BVS — 分支（溢出置位,V=1）
            // ====================================================
            0x70 => { self.branch(self.get_flag(FLAG_V)); }

            // ====================================================
            // SEI — 设置中断禁止
            // ====================================================
            0x78 => { self.set_flag(FLAG_I, true); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            // ====================================================
            // STY — 存 Y 寄存器
            // ====================================================
            0x84 => { let a = self.addr_zero_page(); self.write_byte(a, self.y); self.cycles += 3; }
            0x94 => { let a = self.addr_zero_page_x(); self.write_byte(a, self.y); self.cycles += 4; }
            0x8C => { let a = self.addr_absolute(); self.write_byte(a, self.y); self.cycles += 4; }

            // ====================================================
            // STX — 存 X 寄存器
            // ====================================================
            0x86 => { let a = self.addr_zero_page(); self.write_byte(a, self.x); self.cycles += 3; }
            0x96 => { let a = self.addr_zero_page_y(); self.write_byte(a, self.x); self.cycles += 4; }
            0x8E => { let a = self.addr_absolute(); self.write_byte(a, self.x); self.cycles += 4; }

            // ====================================================
            // DEY — Y 减 1
            // ====================================================
            0x88 => {
                self.y = self.y.wrapping_sub(1);
                self.update_zn(self.y);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // TXA — 传输 X → A
            // ====================================================
            0x8A => {
                self.a = self.x;
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // BCC — 分支（进位清除,C=0）
            // ====================================================
            0x90 => { self.branch(!self.get_flag(FLAG_C)); }

            // ====================================================
            // TYA — 传输 Y → A
            // ====================================================
            0x98 => {
                self.a = self.y;
                self.update_zn(self.a);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // TXS — 传输 X → SP（不改变标志位！）
            // ====================================================
            0x9A => {
                self.sp = self.x;
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // LDY — Load Y Register
            // ====================================================
            0xA0 => { let a = self.addr_immediate(); self.y = self.read_byte(a); self.update_zn(self.y); self.cycles += 2; }
            0xA4 => { let a = self.addr_zero_page(); self.y = self.read_byte(a); self.update_zn(self.y); self.cycles += 3; }
            0xB4 => { let a = self.addr_zero_page_x(); self.y = self.read_byte(a); self.update_zn(self.y); self.cycles += 4; }
            0xAC => { let a = self.addr_absolute(); self.y = self.read_byte(a); self.update_zn(self.y); self.cycles += 4; }
            0xBC => { let a = self.addr_absolute_x(); self.y = self.read_byte(a); self.update_zn(self.y); self.cycles += 4; }

            // ====================================================
            // LDX — Load X Register
            // ====================================================
            0xA2 => { let a = self.addr_immediate(); self.x = self.read_byte(a); self.update_zn(self.x); self.cycles += 2; }
            0xA6 => { let a = self.addr_zero_page(); self.x = self.read_byte(a); self.update_zn(self.x); self.cycles += 3; }
            0xB6 => { let a = self.addr_zero_page_y(); self.x = self.read_byte(a); self.update_zn(self.x); self.cycles += 4; }
            0xAE => { let a = self.addr_absolute(); self.x = self.read_byte(a); self.update_zn(self.x); self.cycles += 4; }
            0xBE => { let a = self.addr_absolute_y(); self.x = self.read_byte(a); self.update_zn(self.x); self.cycles += 4; }

            // ====================================================
            // TAY — 传输 A → Y
            // ====================================================
            0xA8 => {
                self.y = self.a;
                self.update_zn(self.y);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // TAX — 传输 A → X
            // ====================================================
            0xAA => {
                self.x = self.a;
                self.update_zn(self.x);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // BCS — 分支（进位置位,C=1）
            // ====================================================
            0xB0 => { self.branch(self.get_flag(FLAG_C)); }

            // ====================================================
            // CLV — 清除溢出
            // ====================================================
            0xB8 => { self.set_flag(FLAG_V, false); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            // ====================================================
            // TSX — 传输 SP → X
            // ====================================================
            0xBA => {
                self.x = self.sp;
                self.update_zn(self.x);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // CPY — 比较 Y
            // ====================================================
            0xC0 => { let a = self.addr_immediate(); self.compare(self.y, self.read_byte(a)); self.cycles += 2; }
            0xC4 => { let a = self.addr_zero_page(); self.compare(self.y, self.read_byte(a)); self.cycles += 3; }
            0xCC => { let a = self.addr_absolute(); self.compare(self.y, self.read_byte(a)); self.cycles += 4; }

            // ====================================================
            // CMP — 比较 A
            // ====================================================
            0xC9 => { let a = self.addr_immediate(); self.compare(self.a, self.read_byte(a)); self.cycles += 2; }
            0xC5 => { let a = self.addr_zero_page(); self.compare(self.a, self.read_byte(a)); self.cycles += 3; }
            0xD5 => { let a = self.addr_zero_page_x(); self.compare(self.a, self.read_byte(a)); self.cycles += 4; }
            0xCD => { let a = self.addr_absolute(); self.compare(self.a, self.read_byte(a)); self.cycles += 4; }
            0xDD => { let a = self.addr_absolute_x(); self.compare(self.a, self.read_byte(a)); self.cycles += 4; }
            0xD9 => { let a = self.addr_absolute_y(); self.compare(self.a, self.read_byte(a)); self.cycles += 4; }
            0xC1 => { let a = self.addr_indirect_x(); self.compare(self.a, self.read_byte(a)); self.cycles += 6; }
            0xD1 => { let a = self.addr_indirect_y(); self.compare(self.a, self.read_byte(a)); self.cycles += 5; }

            // ====================================================
            // DEC — 内存递减
            // ====================================================
            0xC6 => { let a = self.addr_zero_page(); let v = self.read_byte(a).wrapping_sub(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 5; }
            0xD6 => { let a = self.addr_zero_page_x(); let v = self.read_byte(a).wrapping_sub(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 6; }
            0xCE => { let a = self.addr_absolute(); let v = self.read_byte(a).wrapping_sub(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 6; }
            0xDE => { let a = self.addr_absolute_x(); let v = self.read_byte(a).wrapping_sub(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 7; }

            // ====================================================
            // INY — Y 加 1
            // ====================================================
            0xC8 => {
                self.y = self.y.wrapping_add(1);
                self.update_zn(self.y);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // DEX — X 减 1
            // ====================================================
            0xCA => {
                self.x = self.x.wrapping_sub(1);
                self.update_zn(self.x);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // BNE — 分支（不等于,Z=0）
            // ====================================================
            0xD0 => { self.branch(!self.get_flag(FLAG_Z)); }

            // ====================================================
            // CLD — 清除十进制模式
            // ====================================================
            0xD8 => { self.set_flag(FLAG_D, false); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            // ====================================================
            // CPX — 比较 X
            // ====================================================
            0xE0 => { let a = self.addr_immediate(); self.compare(self.x, self.read_byte(a)); self.cycles += 2; }
            0xE4 => { let a = self.addr_zero_page(); self.compare(self.x, self.read_byte(a)); self.cycles += 3; }
            0xEC => { let a = self.addr_absolute(); self.compare(self.x, self.read_byte(a)); self.cycles += 4; }

            // ====================================================
            // SBC — 带借位减法 (A = A - M - (1-C))
            // ====================================================
            0xE9 => { let a = self.addr_immediate(); self.sbc(a); self.cycles += 2; }
            0xE5 => { let a = self.addr_zero_page(); self.sbc(a); self.cycles += 3; }
            0xF5 => { let a = self.addr_zero_page_x(); self.sbc(a); self.cycles += 4; }
            0xED => { let a = self.addr_absolute(); self.sbc(a); self.cycles += 4; }
            0xFD => { let a = self.addr_absolute_x(); self.sbc(a); self.cycles += 4; }
            0xF9 => { let a = self.addr_absolute_y(); self.sbc(a); self.cycles += 4; }
            0xE1 => { let a = self.addr_indirect_x(); self.sbc(a); self.cycles += 6; }
            0xF1 => { let a = self.addr_indirect_y(); self.sbc(a); self.cycles += 5; }

            // ====================================================
            // INC — 内存递增
            // ====================================================
            0xE6 => { let a = self.addr_zero_page(); let v = self.read_byte(a).wrapping_add(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 5; }
            0xF6 => { let a = self.addr_zero_page_x(); let v = self.read_byte(a).wrapping_add(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 6; }
            0xEE => { let a = self.addr_absolute(); let v = self.read_byte(a).wrapping_add(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 6; }
            0xFE => { let a = self.addr_absolute_x(); let v = self.read_byte(a).wrapping_add(1); self.write_byte(a, v); self.update_zn(v); self.cycles += 7; }

            // ====================================================
            // INX — X 加 1
            // ====================================================
            0xE8 => {
                self.x = self.x.wrapping_add(1);
                self.update_zn(self.x);
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // NOP — 空操作
            // ====================================================
            0xEA => {
                self.pc = self.pc.wrapping_add(1);
                self.cycles += 2;
            }

            // ====================================================
            // BEQ — 分支（等于,Z=1）
            // ====================================================
            0xF0 => { self.branch(self.get_flag(FLAG_Z)); }

            // ====================================================
            // SED — 设置十进制模式
            // ====================================================
            0xF8 => { self.set_flag(FLAG_D, true); self.pc = self.pc.wrapping_add(1); self.cycles += 2; }

            _ => {
                panic!("未实现的 opcode: {:#04X} at PC={:#06X}", opcode, self.pc);
            }
        }
    }

    // ============================================================
    // 指令辅助方法
    // ============================================================

    fn branch(&mut self, condition: bool) {
        let offset = self.read_byte(self.pc.wrapping_add(1)) as i8;
        self.pc = self.pc.wrapping_add(2);
        self.cycles += 2;
        if condition {
            self.pc = self.pc.wrapping_add(offset as u16);
            self.cycles += 1; // +1 if branch taken
        }
    }

    /// ADC — 带进位加法
    fn adc(&mut self, addr: u16) {
        let m = self.read_byte(addr);
        let c = if self.get_flag(FLAG_C) { 1u8 } else { 0u8 };
        let result = self.a as u16 + m as u16 + c as u16;
        // 进位：结果 > 255
        self.set_flag(FLAG_C, result > 0xFF);
        // 溢出：两个同号数相加得异号
        self.set_flag(FLAG_V, ((self.a ^ m) & 0x80) == 0 && ((self.a ^ result as u8) & 0x80) != 0);
        self.a = result as u8;
        self.update_zn(self.a);
    }

    /// SBC — 带借位减法
    fn sbc(&mut self, addr: u16) {
        let m = self.read_byte(addr);
        let c = if self.get_flag(FLAG_C) { 1u16 } else { 0u16 };
        let result = self.a as u16 + (!m as u16) + c; // A - M - (1-C) = A + ~M + C
        self.set_flag(FLAG_C, result > 0xFF);
        self.set_flag(FLAG_V, ((self.a ^ m) & 0x80) != 0 && ((self.a ^ result as u8) & 0x80) != 0);
        self.a = result as u8;
        self.update_zn(self.a);
    }

    /// 比较 — 做减法但不保存结果，更新 C/Z/N
    fn compare(&mut self, reg: u8, m: u8) {
        self.set_flag(FLAG_C, reg >= m);
        self.set_flag(FLAG_Z, reg == m);
        self.set_flag(FLAG_N, (reg.wrapping_sub(m) & 0x80) != 0);
    }
}
