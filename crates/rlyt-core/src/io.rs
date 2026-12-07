// Okay this will be funny, since I never properly worked with Rust
// So baby-steps first, we start with the endian-aware reader/writer

// Attributes I can attach, similar to __attribute__(())
// So I choose Debug for printing,
//             Eq, PartialEq for equality stuff like == and !=
//             Clone to give it a Java-like clone() function
//             Copy to not move the value but create a copy it on reassignment instead
#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum Endianess {
    Big,
    Little
}

// Let's first start with the Reader
// Good thing I know structs from C already!
//
// This is straight forward except THIS funky syntax!
// So to make a generic parameter (like T in Java, or wherever) we denote it similar
// in angle brackets <>. The funky part is the ' in front of my type.
//
// It is used to denote a lifetime. We use it to tell the compiler basically that
// "our reader must not outlive our byte buffer "'a" we borrow from". Which is pretty neat.
pub struct EndianReader<'a> {
    data: &'a [u8],
    pos: usize,
    pub byte_order: Endianess
}

pub struct EndianWriter {
    data: Vec<u8>,
    pub byte_order: Endianess
}

//
// Implementations
//

pub fn align(value: usize, alignment: usize) -> usize {
    let remainder = value % alignment;
    
    if remainder == 0 {
        value
    } else {
        value + (alignment - remainder)
    }
}

impl<'a> EndianReader<'a> {
    // This is how you do constructors apparently, you define a new function
    pub fn new(data: &'a [u8], byte_order: Endianess) -> Self {
        Self {
            data,
            pos: 0,
            byte_order
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn read_i8(&mut self) -> i8 {
        self.read_u8() as i8
    }

    pub fn read_i16(&mut self) -> i16 {
        self.read_u16() as i16
    }

    pub fn read_i32(&mut self) -> i32 {
        self.read_u32() as i32
    }

    pub fn read_f32(&mut self) -> f32 {
        let bytes = self.read_bytes();
        match self.byte_order {
            Endianess::Big    => f32::from_be_bytes(bytes),
            Endianess::Little => f32::from_le_bytes(bytes)
        }
    }

    pub fn read_u8(&mut self) -> u8 {
        let [byte] = self.read_bytes(); // array destructuring
        byte
    }

    pub fn read_u16(&mut self) -> u16 {
        let bytes = self.read_bytes();
        match self.byte_order {
            Endianess::Big    => u16::from_be_bytes(bytes),
            Endianess::Little => u16::from_le_bytes(bytes),
        }
    }

    pub fn read_u24(&mut self) -> u32 {
        let [b0, b1, b2] = self.read_bytes();
        match self.byte_order {
            Endianess::Big    => u32::from_be_bytes([0, b0, b1, b2]),
            Endianess::Little => u32::from_le_bytes([b0, b1, b2, 0]),
        }
    }

    pub fn read_u32(&mut self) -> u32 {
        let bytes = self.read_bytes();
        match self.byte_order {
            Endianess::Big    => u32::from_be_bytes(bytes),
            Endianess::Little => u32::from_le_bytes(bytes)
        }
    }

    pub fn read_str(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos] != b'\0' {
            self.pos += 1;
        }

        let bytes = &self.data[start..self.pos];
        if self.pos < self.data.len() {
            self.pos += 1;
        }

        String::from_utf8_lossy(bytes).into_owned()
    }

    pub fn seek(&mut self, pos: usize) {
        self.pos = pos;
    }

    pub fn skip(&mut self, count: usize) {
        self.pos += count;
    }

    pub fn align(&mut self, alignment: usize) {
        let rem = self.pos % alignment;
        if rem != 0 {
            self.pos += alignment - rem;
        }
    }

    pub fn read_slice(&mut self, len: usize) -> &'a [u8] {
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        slice
    }

    // This declaration looks scarier than it is!
    // We denote our generic parameter N (const making it compile time)
    // and the accompanying [u8; N] tells us, we have an array of size N!
    fn read_bytes<const N: usize>(&mut self) -> [u8; N] {
        let slice = &self.data[self.pos..self.pos + N]; // This is self-explanatory for anyone who knows Python
        self.pos += N;

        // This is cool. We perform a conversion from a dynamic slice to our fixed size
        // array. And we use unwrap to unwrap our Result we get from there, pretty neat, ngl!
        slice.try_into().unwrap()
    }
}

impl EndianWriter {
    pub fn new(byte_order: Endianess) -> Self {
        Self {
            data: Vec::new(),
            byte_order
        }
    }

    pub fn pos(&self) -> usize {
        self.data.len()
    }

    pub fn write_u8(&mut self, byte: u8) {
        self.data.push(byte);
    }

    pub fn write_u16(&mut self, value: u16) {
        let bytes = match self.byte_order {
            Endianess::Big    => value.to_be_bytes(),
            Endianess::Little => value.to_le_bytes(),
        };
        self.data.extend_from_slice(&bytes);
    }

    pub fn write_u24(&mut self, value: u32) {
        let bytes = match self.byte_order {
            Endianess::Big    => &value.to_be_bytes()[1..4], // drop top byte
            Endianess::Little => &value.to_le_bytes()[0..3], // drop top byte
        };
        self.data.extend_from_slice(bytes);
    }

    pub fn write_u32(&mut self, value: u32) {
        let bytes = match self.byte_order {
            Endianess::Big    => value.to_be_bytes(),
            Endianess::Little => value.to_le_bytes(),
        };
        self.data.extend_from_slice(&bytes);
    }

    pub fn write_f32(&mut self, value: f32) {
        self.write_u32(value.to_bits());
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.data.extend_from_slice(bytes);
    }

    /// Writes a null-terminated UTF-8 string
    pub fn write_str(&mut self, s: &str) {
        self.data.extend_from_slice(s.as_bytes());
        self.data.push(0);
    }

    /// Pads with 0x00 bytes up to the next multiple of `alignment`
    pub fn align(&mut self, alignment: usize) {
        let rem = self.data.len() % alignment;
        if rem != 0 {
            self.data.resize(self.data.len() + (alignment - rem), 0);
        }
    }

    /// Overwrites a `u32` at an earlier offset
    pub fn patch_u32(&mut self, offset: usize, value: u32) {
        let bytes = match self.byte_order {
            Endianess::Big => value.to_be_bytes(),
            Endianess::Little => value.to_le_bytes(),
        };
        self.data[offset..offset + 4].copy_from_slice(&bytes);
    }

    /// Consumes the writer and returns the owned byte buffer
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}