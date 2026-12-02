//! Código QR idéntico a la librería `qrcode` de Python (misma segmentación de
//! datos con `optimize=20`, misma elección de versión y de máscara), y su imagen
//! PIL (`box_size`, `border`).

use super::raster::GrayImage;

const MODE_NUMBER: u8 = 1;
const MODE_ALPHA_NUM: u8 = 2;
const MODE_8BIT: u8 = 4;

/// Niveles de corrección con los valores de `qrcode.constants`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ecc {
    L = 1,
    M = 0,
    Q = 3,
    H = 2,
}

impl Ecc {
    fn offset(self) -> usize {
        match self {
            Ecc::L => 0,
            Ecc::M => 1,
            Ecc::Q => 2,
            Ecc::H => 3,
        }
    }
}

const ALPHA_NUM: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

const PATTERN_POSITION_TABLE: [&[usize]; 40] = [
    &[], &[6, 18], &[6, 22], &[6, 26], &[6, 30], &[6, 34], &[6, 22, 38], &[6, 24, 42],
    &[6, 26, 46], &[6, 28, 50], &[6, 30, 54], &[6, 32, 58], &[6, 34, 62], &[6, 26, 46, 66],
    &[6, 26, 48, 70], &[6, 26, 50, 74], &[6, 30, 54, 78], &[6, 30, 56, 82], &[6, 30, 58, 86],
    &[6, 34, 62, 90], &[6, 28, 50, 72, 94], &[6, 26, 50, 74, 98], &[6, 30, 54, 78, 102],
    &[6, 28, 54, 80, 106], &[6, 32, 58, 84, 110], &[6, 30, 58, 86, 114], &[6, 34, 62, 90, 118],
    &[6, 26, 50, 74, 98, 122], &[6, 30, 54, 78, 102, 126], &[6, 26, 52, 78, 104, 130],
    &[6, 30, 56, 82, 108, 134], &[6, 34, 60, 86, 112, 138], &[6, 30, 58, 86, 114, 142],
    &[6, 34, 62, 90, 118, 146], &[6, 30, 54, 78, 102, 126, 150], &[6, 24, 50, 76, 102, 128, 154],
    &[6, 28, 54, 80, 106, 132, 158], &[6, 32, 58, 84, 110, 136, 162], &[6, 26, 54, 82, 110, 138, 166],
    &[6, 30, 58, 86, 114, 142, 170],
];

static RS_BLOCK_TABLE: [&[usize]; 160] = [
    &[1, 26, 19],
    &[1, 26, 16],
    &[1, 26, 13],
    &[1, 26, 9],
    &[1, 44, 34],
    &[1, 44, 28],
    &[1, 44, 22],
    &[1, 44, 16],
    &[1, 70, 55],
    &[1, 70, 44],
    &[2, 35, 17],
    &[2, 35, 13],
    &[1, 100, 80],
    &[2, 50, 32],
    &[2, 50, 24],
    &[4, 25, 9],
    &[1, 134, 108],
    &[2, 67, 43],
    &[2, 33, 15, 2, 34, 16],
    &[2, 33, 11, 2, 34, 12],
    &[2, 86, 68],
    &[4, 43, 27],
    &[4, 43, 19],
    &[4, 43, 15],
    &[2, 98, 78],
    &[4, 49, 31],
    &[2, 32, 14, 4, 33, 15],
    &[4, 39, 13, 1, 40, 14],
    &[2, 121, 97],
    &[2, 60, 38, 2, 61, 39],
    &[4, 40, 18, 2, 41, 19],
    &[4, 40, 14, 2, 41, 15],
    &[2, 146, 116],
    &[3, 58, 36, 2, 59, 37],
    &[4, 36, 16, 4, 37, 17],
    &[4, 36, 12, 4, 37, 13],
    &[2, 86, 68, 2, 87, 69],
    &[4, 69, 43, 1, 70, 44],
    &[6, 43, 19, 2, 44, 20],
    &[6, 43, 15, 2, 44, 16],
    &[4, 101, 81],
    &[1, 80, 50, 4, 81, 51],
    &[4, 50, 22, 4, 51, 23],
    &[3, 36, 12, 8, 37, 13],
    &[2, 116, 92, 2, 117, 93],
    &[6, 58, 36, 2, 59, 37],
    &[4, 46, 20, 6, 47, 21],
    &[7, 42, 14, 4, 43, 15],
    &[4, 133, 107],
    &[8, 59, 37, 1, 60, 38],
    &[8, 44, 20, 4, 45, 21],
    &[12, 33, 11, 4, 34, 12],
    &[3, 145, 115, 1, 146, 116],
    &[4, 64, 40, 5, 65, 41],
    &[11, 36, 16, 5, 37, 17],
    &[11, 36, 12, 5, 37, 13],
    &[5, 109, 87, 1, 110, 88],
    &[5, 65, 41, 5, 66, 42],
    &[5, 54, 24, 7, 55, 25],
    &[11, 36, 12, 7, 37, 13],
    &[5, 122, 98, 1, 123, 99],
    &[7, 73, 45, 3, 74, 46],
    &[15, 43, 19, 2, 44, 20],
    &[3, 45, 15, 13, 46, 16],
    &[1, 135, 107, 5, 136, 108],
    &[10, 74, 46, 1, 75, 47],
    &[1, 50, 22, 15, 51, 23],
    &[2, 42, 14, 17, 43, 15],
    &[5, 150, 120, 1, 151, 121],
    &[9, 69, 43, 4, 70, 44],
    &[17, 50, 22, 1, 51, 23],
    &[2, 42, 14, 19, 43, 15],
    &[3, 141, 113, 4, 142, 114],
    &[3, 70, 44, 11, 71, 45],
    &[17, 47, 21, 4, 48, 22],
    &[9, 39, 13, 16, 40, 14],
    &[3, 135, 107, 5, 136, 108],
    &[3, 67, 41, 13, 68, 42],
    &[15, 54, 24, 5, 55, 25],
    &[15, 43, 15, 10, 44, 16],
    &[4, 144, 116, 4, 145, 117],
    &[17, 68, 42],
    &[17, 50, 22, 6, 51, 23],
    &[19, 46, 16, 6, 47, 17],
    &[2, 139, 111, 7, 140, 112],
    &[17, 74, 46],
    &[7, 54, 24, 16, 55, 25],
    &[34, 37, 13],
    &[4, 151, 121, 5, 152, 122],
    &[4, 75, 47, 14, 76, 48],
    &[11, 54, 24, 14, 55, 25],
    &[16, 45, 15, 14, 46, 16],
    &[6, 147, 117, 4, 148, 118],
    &[6, 73, 45, 14, 74, 46],
    &[11, 54, 24, 16, 55, 25],
    &[30, 46, 16, 2, 47, 17],
    &[8, 132, 106, 4, 133, 107],
    &[8, 75, 47, 13, 76, 48],
    &[7, 54, 24, 22, 55, 25],
    &[22, 45, 15, 13, 46, 16],
    &[10, 142, 114, 2, 143, 115],
    &[19, 74, 46, 4, 75, 47],
    &[28, 50, 22, 6, 51, 23],
    &[33, 46, 16, 4, 47, 17],
    &[8, 152, 122, 4, 153, 123],
    &[22, 73, 45, 3, 74, 46],
    &[8, 53, 23, 26, 54, 24],
    &[12, 45, 15, 28, 46, 16],
    &[3, 147, 117, 10, 148, 118],
    &[3, 73, 45, 23, 74, 46],
    &[4, 54, 24, 31, 55, 25],
    &[11, 45, 15, 31, 46, 16],
    &[7, 146, 116, 7, 147, 117],
    &[21, 73, 45, 7, 74, 46],
    &[1, 53, 23, 37, 54, 24],
    &[19, 45, 15, 26, 46, 16],
    &[5, 145, 115, 10, 146, 116],
    &[19, 75, 47, 10, 76, 48],
    &[15, 54, 24, 25, 55, 25],
    &[23, 45, 15, 25, 46, 16],
    &[13, 145, 115, 3, 146, 116],
    &[2, 74, 46, 29, 75, 47],
    &[42, 54, 24, 1, 55, 25],
    &[23, 45, 15, 28, 46, 16],
    &[17, 145, 115],
    &[10, 74, 46, 23, 75, 47],
    &[10, 54, 24, 35, 55, 25],
    &[19, 45, 15, 35, 46, 16],
    &[17, 145, 115, 1, 146, 116],
    &[14, 74, 46, 21, 75, 47],
    &[29, 54, 24, 19, 55, 25],
    &[11, 45, 15, 46, 46, 16],
    &[13, 145, 115, 6, 146, 116],
    &[14, 74, 46, 23, 75, 47],
    &[44, 54, 24, 7, 55, 25],
    &[59, 46, 16, 1, 47, 17],
    &[12, 151, 121, 7, 152, 122],
    &[12, 75, 47, 26, 76, 48],
    &[39, 54, 24, 14, 55, 25],
    &[22, 45, 15, 41, 46, 16],
    &[6, 151, 121, 14, 152, 122],
    &[6, 75, 47, 34, 76, 48],
    &[46, 54, 24, 10, 55, 25],
    &[2, 45, 15, 64, 46, 16],
    &[17, 152, 122, 4, 153, 123],
    &[29, 74, 46, 14, 75, 47],
    &[49, 54, 24, 10, 55, 25],
    &[24, 45, 15, 46, 46, 16],
    &[4, 152, 122, 18, 153, 123],
    &[13, 74, 46, 32, 75, 47],
    &[48, 54, 24, 14, 55, 25],
    &[42, 45, 15, 32, 46, 16],
    &[20, 147, 117, 4, 148, 118],
    &[40, 75, 47, 7, 76, 48],
    &[43, 54, 24, 22, 55, 25],
    &[10, 45, 15, 67, 46, 16],
    &[19, 148, 118, 6, 149, 119],
    &[18, 75, 47, 31, 76, 48],
    &[34, 54, 24, 34, 55, 25],
    &[20, 45, 15, 61, 46, 16],
];

struct Segment {
    mode: u8,
    data: Vec<u8>,
}

fn is_alnum_byte(b: u8) -> bool {
    ALPHA_NUM.contains(&b)
}

/// `_optimal_split(data, pattern)`: alterna trozos que no coinciden / coinciden.
fn optimal_split(data: &[u8], pred: fn(u8) -> bool, minimum: usize, whole: bool) -> Vec<(bool, Vec<u8>)> {
    let mut out = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        // re.search con `pred{minimum,}` (codicioso) o `^pred+$`.
        let found = if whole {
            if rest.iter().all(|b| pred(*b)) {
                Some((0, rest.len()))
            } else {
                None
            }
        } else {
            let mut found = None;
            let mut i = 0;
            while i < rest.len() {
                if pred(rest[i]) {
                    let mut j = i;
                    while j < rest.len() && pred(rest[j]) {
                        j += 1;
                    }
                    if j - i >= minimum {
                        found = Some((i, j));
                        break;
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
            found
        };
        let Some((start, end)) = found else { break };
        if start > 0 {
            out.push((false, rest[..start].to_vec()));
        }
        out.push((true, rest[start..end].to_vec()));
        rest = &rest[end..];
    }
    if !rest.is_empty() {
        out.push((false, rest.to_vec()));
    }
    out
}

/// `util.optimal_data_chunks(data, minimum=20)`.
fn optimal_data_chunks(data: &[u8], minimum: usize) -> Vec<Segment> {
    let whole = data.len() <= minimum;
    let mut segs = Vec::new();
    for (is_num, chunk) in optimal_split(data, |b| b.is_ascii_digit(), minimum, whole) {
        if is_num {
            segs.push(Segment { mode: MODE_NUMBER, data: chunk });
        } else {
            for (is_alpha, sub) in optimal_split(&chunk, is_alnum_byte, minimum, whole) {
                segs.push(Segment { mode: if is_alpha { MODE_ALPHA_NUM } else { MODE_8BIT }, data: sub });
            }
        }
    }
    segs
}

#[derive(Default)]
struct BitBuffer {
    buffer: Vec<u8>,
    length: usize,
}

impl BitBuffer {
    fn put(&mut self, num: u32, length: usize) {
        for i in 0..length {
            self.put_bit(((num >> (length - i - 1)) & 1) == 1);
        }
    }
    fn put_bit(&mut self, bit: bool) {
        let idx = self.length / 8;
        if self.buffer.len() <= idx {
            self.buffer.push(0);
        }
        if bit {
            self.buffer[idx] |= 0x80 >> (self.length % 8);
        }
        self.length += 1;
    }
}

fn mode_size(mode: u8, version: usize) -> usize {
    let t = if version < 10 { 0 } else if version < 27 { 1 } else { 2 };
    match (mode, t) {
        (MODE_NUMBER, 0) => 10,
        (MODE_NUMBER, 1) => 12,
        (MODE_NUMBER, _) => 14,
        (MODE_ALPHA_NUM, 0) => 9,
        (MODE_ALPHA_NUM, 1) => 11,
        (MODE_ALPHA_NUM, _) => 13,
        (_, 0) => 8,
        _ => 16,
    }
}

fn size_class(version: usize) -> usize {
    if version < 10 { 0 } else if version < 27 { 1 } else { 2 }
}

fn write_segment(seg: &Segment, buf: &mut BitBuffer) {
    match seg.mode {
        MODE_NUMBER => {
            for chunk in seg.data.chunks(3) {
                let v: u32 = std::str::from_utf8(chunk).unwrap().parse().unwrap();
                let bits = match chunk.len() {
                    3 => 10,
                    2 => 7,
                    _ => 4,
                };
                buf.put(v, bits);
            }
        }
        MODE_ALPHA_NUM => {
            for chunk in seg.data.chunks(2) {
                let pos = |b: u8| ALPHA_NUM.iter().position(|x| *x == b).unwrap() as u32;
                if chunk.len() > 1 {
                    buf.put(pos(chunk[0]) * 45 + pos(chunk[1]), 11);
                } else {
                    buf.put(pos(chunk[0]), 6);
                }
            }
        }
        _ => {
            for b in &seg.data {
                buf.put(*b as u32, 8);
            }
        }
    }
}

fn rs_blocks(version: usize, ecc: Ecc) -> Vec<(usize, usize)> {
    let row = RS_BLOCK_TABLE[(version - 1) * 4 + ecc.offset()];
    let mut out = Vec::new();
    for t in row.chunks(3) {
        for _ in 0..t[0] {
            out.push((t[1], t[2]));
        }
    }
    out
}

fn bit_limit(version: usize, ecc: Ecc) -> usize {
    rs_blocks(version, ecc).iter().map(|(_, d)| d * 8).sum()
}

struct Gf {
    exp: [u8; 512],
    log: [u8; 256],
}

impl Gf {
    fn new() -> Self {
        let mut exp = [0u8; 512];
        let mut log = [0u8; 256];
        let mut table = [0u32; 256];
        for (i, t) in table.iter_mut().enumerate().take(8) {
            *t = 1 << i;
        }
        for i in 8..256 {
            table[i] = table[i - 4] ^ table[i - 5] ^ table[i - 6] ^ table[i - 8];
        }
        for i in 0..255 {
            log[table[i] as usize] = i as u8;
        }
        for i in 0..512 {
            exp[i] = table[i % 255] as u8;
        }
        Self { exp, log }
    }
    fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] as usize + self.log[b as usize] as usize]
        }
    }
}

fn rs_ec(gf: &Gf, data: &[u8], ec_count: usize) -> Vec<u8> {
    // Polinomio generador: prod (x - a^i).
    let mut gen = vec![1u8];
    for i in 0..ec_count {
        let mut next = vec![0u8; gen.len() + 1];
        for (j, g) in gen.iter().enumerate() {
            next[j] ^= *g;
            next[j + 1] ^= gf.mul(*g, gf.exp[i]);
        }
        gen = next;
    }
    let mut rem = vec![0u8; ec_count];
    for &d in data {
        let factor = d ^ rem[0];
        rem.remove(0);
        rem.push(0);
        for k in 0..ec_count {
            rem[k] ^= gf.mul(gen[k + 1], factor);
        }
    }
    rem
}

fn create_data(version: usize, ecc: Ecc, segs: &[Segment]) -> Option<Vec<u8>> {
    let mut buf = BitBuffer::default();
    for s in segs {
        buf.put(s.mode as u32, 4);
        buf.put(s.data.len() as u32, mode_size(s.mode, version));
        write_segment(s, &mut buf);
    }
    let blocks = rs_blocks(version, ecc);
    let limit: usize = blocks.iter().map(|(_, d)| d * 8).sum();
    if buf.length > limit {
        return None;
    }
    for _ in 0..(limit - buf.length).min(4) {
        buf.put_bit(false);
    }
    let delimit = buf.length % 8;
    if delimit != 0 {
        for _ in 0..(8 - delimit) {
            buf.put_bit(false);
        }
    }
    let fill = (limit - buf.length) / 8;
    for i in 0..fill {
        buf.put(if i % 2 == 0 { 0xEC } else { 0x11 }, 8);
    }

    let gf = Gf::new();
    let mut offset = 0;
    let mut dc: Vec<Vec<u8>> = Vec::new();
    let mut ec: Vec<Vec<u8>> = Vec::new();
    for (total, data_count) in &blocks {
        let d = buf.buffer[offset..offset + data_count].to_vec();
        offset += data_count;
        ec.push(rs_ec(&gf, &d, total - data_count));
        dc.push(d);
    }
    let max_dc = dc.iter().map(|d| d.len()).max().unwrap_or(0);
    let max_ec = ec.iter().map(|d| d.len()).max().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..max_dc {
        for d in &dc {
            if i < d.len() {
                out.push(d[i]);
            }
        }
    }
    for i in 0..max_ec {
        for e in &ec {
            if i < e.len() {
                out.push(e[i]);
            }
        }
    }
    Some(out)
}

fn bch_digit(mut d: u32) -> i32 {
    let mut n = 0;
    while d != 0 {
        n += 1;
        d >>= 1;
    }
    n
}

const G15: u32 = (1 << 10) | (1 << 8) | (1 << 5) | (1 << 4) | (1 << 2) | (1 << 1) | 1;
const G18: u32 = (1 << 12) | (1 << 11) | (1 << 10) | (1 << 9) | (1 << 8) | (1 << 5) | (1 << 2) | 1;
const G15_MASK: u32 = (1 << 14) | (1 << 12) | (1 << 10) | (1 << 4) | (1 << 1);

fn bch_type_info(data: u32) -> u32 {
    let mut d = data << 10;
    while bch_digit(d) - bch_digit(G15) >= 0 {
        d ^= G15 << (bch_digit(d) - bch_digit(G15));
    }
    ((data << 10) | d) ^ G15_MASK
}

fn bch_type_number(data: u32) -> u32 {
    let mut d = data << 12;
    while bch_digit(d) - bch_digit(G18) >= 0 {
        d ^= G18 << (bch_digit(d) - bch_digit(G18));
    }
    (data << 12) | d
}

fn mask(pattern: u8, i: usize, j: usize) -> bool {
    match pattern {
        0 => (i + j) % 2 == 0,
        1 => i % 2 == 0,
        2 => j % 3 == 0,
        3 => (i + j) % 3 == 0,
        4 => (i / 2 + j / 3) % 2 == 0,
        5 => (i * j) % 2 + (i * j) % 3 == 0,
        6 => ((i * j) % 2 + (i * j) % 3) % 2 == 0,
        _ => ((i * j) % 3 + (i + j) % 2) % 2 == 0,
    }
}

/// Matriz QR resultante.
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<Vec<bool>>,
    pub version: usize,
}

struct Builder {
    version: usize,
    ecc: Ecc,
    count: usize,
    modules: Vec<Vec<Option<bool>>>,
    data: Vec<u8>,
}

impl Builder {
    fn make_impl(&mut self, test: bool, mask_pattern: u8) {
        self.count = self.version * 4 + 17;
        self.modules = vec![vec![None; self.count]; self.count];
        self.probe(0, 0);
        self.probe(self.count - 7, 0);
        self.probe(0, self.count - 7);
        self.adjust();
        self.timing();
        self.type_info(test, mask_pattern);
        if self.version >= 7 {
            self.type_number(test);
        }
        self.map_data(mask_pattern);
    }

    fn probe(&mut self, row: usize, col: usize) {
        for r in -1i32..8 {
            let rr = row as i32 + r;
            if rr <= -1 || self.count as i32 <= rr {
                continue;
            }
            for c in -1i32..8 {
                let cc = col as i32 + c;
                if cc <= -1 || self.count as i32 <= cc {
                    continue;
                }
                let on = ((0..=6).contains(&r) && (c == 0 || c == 6))
                    || ((0..=6).contains(&c) && (r == 0 || r == 6))
                    || ((2..=4).contains(&r) && (2..=4).contains(&c));
                self.modules[rr as usize][cc as usize] = Some(on);
            }
        }
    }

    fn adjust(&mut self) {
        let pos = PATTERN_POSITION_TABLE[self.version - 1];
        for &row in pos {
            for &col in pos {
                if self.modules[row][col].is_some() {
                    continue;
                }
                for r in -2i32..3 {
                    for c in -2i32..3 {
                        let on = r == -2 || r == 2 || c == -2 || c == 2 || (r == 0 && c == 0);
                        self.modules[(row as i32 + r) as usize][(col as i32 + c) as usize] = Some(on);
                    }
                }
            }
        }
    }

    fn timing(&mut self) {
        for r in 8..self.count - 8 {
            if self.modules[r][6].is_none() {
                self.modules[r][6] = Some(r % 2 == 0);
            }
        }
        for c in 8..self.count - 8 {
            if self.modules[6][c].is_none() {
                self.modules[6][c] = Some(c % 2 == 0);
            }
        }
    }

    fn type_number(&mut self, test: bool) {
        let bits = bch_type_number(self.version as u32);
        for i in 0..18 {
            let m = !test && ((bits >> i) & 1) == 1;
            self.modules[i / 3][i % 3 + self.count - 8 - 3] = Some(m);
        }
        for i in 0..18 {
            let m = !test && ((bits >> i) & 1) == 1;
            self.modules[i % 3 + self.count - 8 - 3][i / 3] = Some(m);
        }
    }

    fn type_info(&mut self, test: bool, mask_pattern: u8) {
        let data = ((self.ecc as u32) << 3) | mask_pattern as u32;
        let bits = bch_type_info(data);
        for i in 0..15 {
            let m = !test && ((bits >> i) & 1) == 1;
            if i < 6 {
                self.modules[i][8] = Some(m);
            } else if i < 8 {
                self.modules[i + 1][8] = Some(m);
            } else {
                self.modules[self.count - 15 + i][8] = Some(m);
            }
        }
        for i in 0..15 {
            let m = !test && ((bits >> i) & 1) == 1;
            if i < 8 {
                self.modules[8][self.count - i - 1] = Some(m);
            } else if i < 9 {
                self.modules[8][15 - i - 1 + 1] = Some(m);
            } else {
                self.modules[8][15 - i - 1] = Some(m);
            }
        }
        self.modules[self.count - 8][8] = Some(!test);
    }

    fn map_data(&mut self, mask_pattern: u8) {
        let mut inc: i32 = -1;
        let mut row: i32 = self.count as i32 - 1;
        let mut bit_index: i32 = 7;
        let mut byte_index = 0usize;
        let mut col = self.count as i32 - 1;
        while col > 0 {
            let mut c0 = col;
            if c0 <= 6 {
                c0 -= 1;
            }
            loop {
                for c in [c0, c0 - 1] {
                    let (r, cu) = (row as usize, c as usize);
                    if self.modules[r][cu].is_none() {
                        let mut dark = false;
                        if byte_index < self.data.len() {
                            dark = ((self.data[byte_index] >> bit_index) & 1) == 1;
                        }
                        if mask(mask_pattern, r, cu) {
                            dark = !dark;
                        }
                        self.modules[r][cu] = Some(dark);
                        bit_index -= 1;
                        if bit_index == -1 {
                            byte_index += 1;
                            bit_index = 7;
                        }
                    }
                }
                row += inc;
                if row < 0 || self.count as i32 <= row {
                    row -= inc;
                    inc = -inc;
                    break;
                }
            }
            col -= 2;
        }
    }

    fn bools(&self) -> Vec<Vec<bool>> {
        self.modules.iter().map(|r| r.iter().map(|m| m.unwrap_or(false)).collect()).collect()
    }
}

fn lost_point(m: &[Vec<bool>]) -> u64 {
    let n = m.len();
    let mut lost = 0u64;
    // Nivel 1
    let mut container = vec![0u64; n + 1];
    for row in m.iter() {
        let mut prev = row[0];
        let mut len = 0usize;
        for &v in row.iter() {
            if v == prev {
                len += 1;
            } else {
                if len >= 5 {
                    container[len] += 1;
                }
                len = 1;
                prev = v;
            }
        }
        if len >= 5 {
            container[len] += 1;
        }
    }
    for col in 0..n {
        let mut prev = m[0][col];
        let mut len = 0usize;
        for row in m.iter() {
            if row[col] == prev {
                len += 1;
            } else {
                if len >= 5 {
                    container[len] += 1;
                }
                len = 1;
                prev = row[col];
            }
        }
        if len >= 5 {
            container[len] += 1;
        }
    }
    for (l, c) in container.iter().enumerate().skip(5) {
        lost += c * (l as u64 - 2);
    }
    // Nivel 2
    for row in 0..n - 1 {
        let this = &m[row];
        let next = &m[row + 1];
        let mut col = 0;
        while col < n - 1 {
            let tr = this[col + 1];
            if tr != next[col + 1] {
                col += 1; // next(iter): salta una columna adicional
            } else if tr != this[col] || tr != next[col] {
            } else {
                lost += 3;
            }
            col += 1;
        }
    }
    // Nivel 3
    if n > 10 {
        for row in m.iter() {
            let mut col = 0;
            while col < n - 10 {
                let r = |k: usize| row[col + k];
                if !r(1) && r(4) && !r(5) && r(6) && !r(9)
                    && ((r(0) && r(2) && r(3) && !r(7) && !r(8) && !r(10))
                        || (!r(0) && !r(2) && !r(3) && r(7) && r(8) && r(10)))
                {
                    lost += 40;
                }
                if r(10) {
                    col += 1;
                }
                col += 1;
            }
        }
        for col in 0..n {
            let mut row = 0;
            while row < n - 10 {
                let r = |k: usize| m[row + k][col];
                if !r(1) && r(4) && !r(5) && r(6) && !r(9)
                    && ((r(0) && r(2) && r(3) && !r(7) && !r(8) && !r(10))
                        || (!r(0) && !r(2) && !r(3) && r(7) && r(8) && r(10)))
                {
                    lost += 40;
                }
                if r(10) {
                    row += 1;
                }
                row += 1;
            }
        }
    }
    // Nivel 4
    let dark: usize = m.iter().map(|r| r.iter().filter(|v| **v).count()).sum();
    let percent = dark as f64 / (n * n) as f64;
    let rating = ((percent * 100.0 - 50.0).abs() / 5.0) as u64;
    lost + rating * 10
}

/// Equivalente a `qr = QRCode(version=start, error_correction=ecc); qr.add_data(text); qr.make(fit=True)`.
pub fn encode(text: &str, ecc: Ecc, start_version: usize) -> Option<QrMatrix> {
    let segs = optimal_data_chunks(text.as_bytes(), 20);
    // best_fit
    let mut start = start_version;
    let version = loop {
        let mut buf = BitBuffer::default();
        for s in &segs {
            buf.put(s.mode as u32, 4);
            buf.put(s.data.len() as u32, mode_size(s.mode, start));
            write_segment(s, &mut buf);
        }
        let needed = buf.length;
        // bisect_left(BIT_LIMIT_TABLE[ecc], needed, start): primer v >= start con límite >= needed.
        let mut v = start;
        while v <= 40 && bit_limit(v, ecc) < needed {
            v += 1;
        }
        if v == 41 {
            return None;
        }
        if size_class(v) != size_class(start) {
            start = v;
            continue;
        }
        break v;
    };
    let data = create_data(version, ecc, &segs)?;
    let mut b = Builder { version, ecc, count: 0, modules: Vec::new(), data };
    let mut best = 0u8;
    let mut min_lost = 0u64;
    for i in 0..8u8 {
        b.make_impl(true, i);
        let lp = lost_point(&b.bools());
        if i == 0 || min_lost > lp {
            min_lost = lp;
            best = i;
        }
    }
    b.make_impl(false, best);
    let modules = b.bools();
    Some(QrMatrix { size: b.count, modules, version })
}

impl QrMatrix {
    /// `qr.make_image(fill_color="black", back_color="white")` (modo "1").
    pub fn to_image(&self, box_size: u32, border: u32) -> GrayImage {
        let px = (self.size as u32 + border * 2) * box_size;
        let mut img = GrayImage::new(px, px, 255);
        for (r, row) in self.modules.iter().enumerate() {
            for (c, on) in row.iter().enumerate() {
                if *on {
                    let x = (c as u32 + border) * box_size;
                    let y = (r as u32 + border) * box_size;
                    img.fill_rect_i(x, y, x + box_size - 1, y + box_size - 1, 0);
                }
            }
        }
        img
    }
}
