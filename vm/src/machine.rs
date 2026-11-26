pub const MEMORY_SIZE: usize = 4096;
const NREGS: usize = 16;

const IP: usize = 0;

type Result<T, E = Error> = core::result::Result<T, E>;
pub struct Machine {
    // Implement me!
    registers: [u32; NREGS],
    memory: [u8; MEMORY_SIZE],
}

#[derive(Debug)]
pub enum Error {
    /// Attempt to create a machine with too large a memory
    MemoryOverflow, //Memory Overflow
    ReferenceInvalidRegister, // Access to invalid register
    InvalidMemoryAccess,      // Access to invalid Memory Position
    InvalidInstruction,       // The instruction is invalid
    IncompleteInstruction,    // The  instrcution is incomplete
    DisplayError,             // Error printing data
}

impl Machine {
    /// Create a new machine in its reset state. The `memory` parameter will
    /// be copied at the beginning of the machine memory.
    ///
    /// # Errors
    /// This function returns an error when the memory exceeds `MEMORY_SIZE`.
    pub fn new(memory: &[u8]) -> Result<Self> {
        if memory.len() > MEMORY_SIZE {
            return Err(Error::MemoryOverflow);
        }
        let mut machine = Machine {
            registers: [0; NREGS],
            memory: [0; MEMORY_SIZE],
        };
        machine.memory[..memory.len()].copy_from_slice(memory);
        Ok(machine)
    }

    /// Run until the program terminates or until an error happens.
    /// If output instructions are run, they print on `fd`.
    #[cfg(feature = "std")]
    pub fn run_on<W: std::io::Write>(&mut self, fd: &mut W) -> Result<()> {
        let mut out = [0u8; 32];

        loop {
            let (done, n) = self.step_on(&mut out)?;

            if n > 0 {
                fd.write_all(&out[..n])
                    .map_err(|_| Error::DisplayError)?;
            }

            if done {
                break;
            }
        }

        Ok(())
    }

    /// Run until the program terminates or until an error happens.
    /// If output instructions are run, they print on standard output.


    /// Execute the next instruction by doing the following steps:
    ///   - decode the instruction located at IP (register 0)
    ///   - increment the IP by the size of the instruction
    ///   - execute the decoded instruction
    ///
    /// If output instructions are run, they print on `fd`.
    /// If an error happens at either of those steps, an error is
    /// returned.
    ///
    /// In case of success, `true` is returned if the program is
    /// terminated (upon encountering an exit instruction), or
    /// `false` if the execution must continue.
    pub fn step_on(&mut self, out: &mut [u8]) -> Result<(bool, usize)> {
        //Fetch
        let instruction_address = self.registers[IP] as usize;
        if instruction_address >= MEMORY_SIZE {
            return Err(Error::InvalidMemoryAccess);
        }
        //Decode
        let opcode = self.memory[instruction_address];

        //Advance IP
        let new_instruction = match opcode {
            1 | 4 | 5 => 4,
            2 | 3 => 3,
            6 | 8 => 2,
            7 => 1,
            _ => return Err(Error::InvalidInstruction),
        };
        self.registers[IP] += new_instruction;

        //Execute
        match opcode {
            1 => self.move_if(instruction_address)?,
            2 => self.store(instruction_address)?,
            3 => self.load(instruction_address)?,
            4 => self.loadimm(instruction_address)?,
            5 => self.sub(instruction_address)?,
            6 => {
                let n = self.out(instruction_address, out)?;
                return Ok((false, n));
            }
            7 => {
                return Ok((true, 0));
            }
            8 => {
                let n = self.out_number(instruction_address, out)?;
                return Ok((false, n));
            }
            _ => return Err(Error::InvalidInstruction),
        }

        Ok((false, 0))
    }

    /// Similar to [`step_on`](Machine::step_on).
    /// If output instructions are run, they print on standard output.
    #[cfg(feature = "std")]
    pub fn run(&mut self) -> Result<()> {
        while !self.step()? {}
        Ok(())
    }

    #[cfg(feature = "std")]
    pub fn step(&mut self) -> Result<bool> {
        use std::io::Write;

        let mut out_buf = [0u8; 256];
        let (exited, n) = self.step_on(&mut out_buf)?;

        if n != 0 {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(&out_buf[..n])
                .map_err(|_| Error::DisplayError)?;
            stdout
                .flush()
                .map_err(|_| Error::DisplayError)?;
        }

        Ok(exited)
    }

    pub fn run_budget_on(&mut self, out: &mut [u8], budget: u32) -> Result<(bool, usize)> {
        let mut total_written = 0;

        for _ in 0..budget {
            if out.len().saturating_sub(total_written) < 12 {
                break;
            }

            let (exited, n) = self.step_on(&mut out[total_written..])?;
            total_written += n;

            if exited {
                return Ok((true, total_written));
            }
        }

        Ok((false, total_written))
    }

    /// Instructions
    /// move if
    fn move_if(&mut self, instruction_address: usize) -> Result<()> {
        if instruction_address + 3 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }
        let ri = self.memory[instruction_address + 1] as usize;
        let rj = self.memory[instruction_address + 2] as usize;
        let rk = self.memory[instruction_address + 3] as usize;
        if ri >= NREGS || rj >= NREGS || rk >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }
        if self.registers[rk] != 0 {
            self.registers[ri] = self.registers[rj];
        }
        Ok(())
    }
    /// store
    fn store(&mut self, instruction_address: usize) -> Result<()> {
        if instruction_address + 2 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }
        let ri = self.memory[instruction_address + 1] as usize;
        let rj = self.memory[instruction_address + 2] as usize;

        if ri >= NREGS || rj >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }
        let addr = self.registers[ri] as usize;
        if addr + 3 >= MEMORY_SIZE {
            return Err(Error::InvalidMemoryAccess);
        }
        let bytes = self.registers[rj].to_le_bytes();

        self.memory[addr..(4 + addr)].copy_from_slice(&bytes);
        Ok(())
    }

    /// load
    fn load(&mut self, instruction_address: usize) -> Result<()> {
        if instruction_address + 2 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }
        let ri = self.memory[instruction_address + 1] as usize;
        let rj = self.memory[instruction_address + 2] as usize;
        if ri >= NREGS || rj >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }
        let addr = self.registers[rj] as usize;
        if addr + 3 >= MEMORY_SIZE {
            return Err(Error::InvalidMemoryAccess);
        }
        let mut bytes = [0; 4];

        bytes.copy_from_slice(&self.memory[addr..(4 + addr)]);
        self.registers[ri] = u32::from_le_bytes(bytes);
        Ok(())
    }
    /// loadimm
    fn loadimm(&mut self, instruction_address: usize) -> Result<()> {
        if instruction_address + 3 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }
        let ri = self.memory[instruction_address + 1] as usize;
        let l = self.memory[instruction_address + 2];
        let h = self.memory[instruction_address + 3];

        if ri >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }

        let imm16_bytes = [l, h];
        let imm16 = i16::from_le_bytes(imm16_bytes);
        self.registers[ri] = imm16 as u32;
        Ok(())
    }
    /// sub
    fn sub(&mut self, instruction_address: usize) -> Result<()> {
        if instruction_address + 3 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }

        let ri = self.memory[instruction_address + 1] as usize;
        let rj = self.memory[instruction_address + 2] as usize;
        let rk = self.memory[instruction_address + 3] as usize;

        if ri >= NREGS || rj >= NREGS || rk >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }
        //Secure Overflow substraction
        //Use Wrapping ri = rj - rk
        self.registers[ri] = self.registers[rj].wrapping_sub(self.registers[rk]);
        Ok(())
    }
    /// out
    fn out(&mut self, instruction_address: usize, out: &mut [u8]) -> Result<usize> {
        if instruction_address + 1 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }

        let ri = self.memory[instruction_address + 1] as usize;
        if ri >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }

        if out.is_empty() {
            return Err(Error::DisplayError);
        }

        out[0] = self.registers[ri] as u8;
        Ok(1)
    }
    /// out_number
 fn out_number(&mut self, instruction_address: usize, out: &mut [u8]) -> Result<usize> {
        if instruction_address + 1 >= MEMORY_SIZE {
            return Err(Error::IncompleteInstruction);
        }

        let ri = self.memory[instruction_address + 1] as usize;
        if ri >= NREGS {
            return Err(Error::ReferenceInvalidRegister);
        }

        let value = self.registers[ri] as i32;

        Self::encode_i32_decimal(value, out).ok_or(Error::DisplayError)
    }
    fn encode_i32_decimal(value: i32, out: &mut [u8]) -> Option<usize> {
        if out.is_empty() {
            return None;
        }

        if value == 0 {
            out[0] = b'0';
            return Some(1);
        }

        let mut n = value as i64;
        let negative = n < 0;

        if negative {
            n = -n;
        }

        let mut tmp = [0u8; 12];
        let mut len = 0;

        while n > 0 {
            tmp[len] = b'0' + (n % 10) as u8;
            n /= 10;
            len += 1;
        }

        let total_len = len + if negative { 1 } else { 0 };

        if total_len > out.len() {
            return None;
        }

        let mut pos = 0;

        if negative {
            out[pos] = b'-';
            pos += 1;
        }

        for i in (0..len).rev() {
            out[pos] = tmp[i];
            pos += 1;
        }

        Some(pos)
    }

    /// Reference onto the machine current set of registers.
    #[must_use]
    pub fn regs(&self) -> &[u32] {
        &self.registers
    }

    /// Sets a register to the given value.
    pub fn set_reg(&mut self, reg: usize, value: u32) -> Result<()> {
        if reg <= 15 {
            self.registers[reg] = value;
            Ok(())
        } else {
            Err(Error::ReferenceInvalidRegister)
        }
    }

    /// Reference onto the machine current memory.
    #[must_use]
    pub fn memory(&self) -> &[u8] {
        &self.memory
    }
}
