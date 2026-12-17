pub const MIN_VERSION: usize = 1;
pub const MAX_VERSION: usize = 40;
pub const QUIET_ZONE: usize = 4;

const MEDIUM_FORMAT_BITS: u32 = 0;
const ECC_CODEWORDS_PER_BLOCK: [usize; 41] = [
    0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28,
    28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
];
const ERROR_CORRECTION_BLOCKS: [usize; 41] = [
    0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23,
    25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
];
const PENALTY_RUN: i32 = 3;
const PENALTY_BLOCK: i32 = 3;
const PENALTY_FINDER: i32 = 40;
const PENALTY_BALANCE: i32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCode {
    pub version: usize,
    pub size: usize,
    pub mask: u8,
    modules: Vec<bool>,
    function: Vec<bool>,
}

impl QrCode {
    pub fn dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.modules[y * self.size + x]
    }

    pub fn dark_runs(&self) -> Vec<(usize, usize, usize)> {
        let mut runs = Vec::new();
        for y in 0..self.size {
            let mut x = 0;
            while x < self.size {
                if !self.dark(x, y) {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < self.size && self.dark(x, y) {
                    x += 1;
                }
                runs.push((start, y, x - start));
            }
        }
        runs
    }

    fn blank(version: usize) -> QrCode {
        let size = version * 4 + 17;
        QrCode {
            version,
            size,
            mask: 0,
            modules: vec![false; size * size],
            function: vec![false; size * size],
        }
    }

    fn set_function(&mut self, x: usize, y: usize, dark: bool) {
        let at = y * self.size + x;
        self.modules[at] = dark;
        self.function[at] = true;
    }

    fn draw_function_patterns(&mut self) {
        let size = self.size;
        for i in 0..size {
            self.set_function(6, i, i % 2 == 0);
            self.set_function(i, 6, i % 2 == 0);
        }
        self.draw_finder(3, 3);
        self.draw_finder(size - 4, 3);
        self.draw_finder(3, size - 4);
        let positions = alignment_positions(self.version);
        let last = positions.len().saturating_sub(1);
        for (i, &x) in positions.iter().enumerate() {
            for (j, &y) in positions.iter().enumerate() {
                let corner = (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0);
                if !corner {
                    self.draw_alignment(x, y);
                }
            }
        }
        self.draw_format_bits(0);
        self.draw_version();
    }

    fn draw_finder(&mut self, cx: usize, cy: usize) {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let x = cx as i32 + dx;
                let y = cy as i32 + dy;
                if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
                    continue;
                }
                let ring = dx.abs().max(dy.abs());
                self.set_function(x as usize, y as usize, ring != 2 && ring != 4);
            }
        }
    }

    fn draw_alignment(&mut self, cx: usize, cy: usize) {
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                let ring = dx.abs().max(dy.abs());
                self.set_function(
                    (cx as i32 + dx) as usize,
                    (cy as i32 + dy) as usize,
                    ring != 1,
                );
            }
        }
    }

    fn draw_format_bits(&mut self, mask: u8) {
        let data = (MEDIUM_FORMAT_BITS << 3) | u32::from(mask);
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;
        let bit = |i: u32| (bits >> i) & 1 != 0;
        for i in 0..=5 {
            self.set_function(8, i as usize, bit(i));
        }
        self.set_function(8, 7, bit(6));
        self.set_function(8, 8, bit(7));
        self.set_function(7, 8, bit(8));
        for i in 9..15 {
            self.set_function(14 - i as usize, 8, bit(i));
        }
        let size = self.size;
        for i in 0..8 {
            self.set_function(size - 1 - i as usize, 8, bit(i));
        }
        for i in 8..15 {
            self.set_function(8, size - 15 + i as usize, bit(i));
        }
        self.set_function(8, size - 8, true);
    }

    fn draw_version(&mut self) {
        if self.version < 7 {
            return;
        }
        let version = self.version as u32;
        let mut rem = version;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        let bits = (version << 12) | rem;
        for i in 0..18u32 {
            let dark = (bits >> i) & 1 != 0;
            let a = self.size - 11 + (i % 3) as usize;
            let b = (i / 3) as usize;
            self.set_function(a, b, dark);
            self.set_function(b, a, dark);
        }
    }

    fn draw_codewords(&mut self, data: &[u8]) {
        let size = self.size as i32;
        let total = data.len() * 8;
        let mut bit = 0usize;
        let mut right = size - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            for vert in 0..size {
                for j in 0..2 {
                    let x = (right - j) as usize;
                    let upward = (right + 1) & 2 == 0;
                    let y = (if upward { size - 1 - vert } else { vert }) as usize;
                    let at = y * self.size + x;
                    if !self.function[at] && bit < total {
                        self.modules[at] = (data[bit >> 3] >> (7 - (bit & 7))) & 1 != 0;
                        bit += 1;
                    }
                }
            }
            right -= 2;
        }
    }

    fn apply_mask(&mut self, mask: u8) {
        for y in 0..self.size {
            for x in 0..self.size {
                let at = y * self.size + x;
                if !self.function[at] && masked(mask, x, y) {
                    self.modules[at] = !self.modules[at];
                }
            }
        }
    }

    fn penalty(&self) -> i32 {
        let size = self.size;
        let mut score = 0;
        for horizontal in [true, false] {
            for line in 0..size {
                let at = |i: usize| {
                    if horizontal {
                        self.dark(i, line)
                    } else {
                        self.dark(line, i)
                    }
                };
                let mut color = false;
                let mut run = 0i32;
                let mut history = [0i32; 7];
                for i in 0..size {
                    if at(i) == color {
                        run += 1;
                        if run == 5 {
                            score += PENALTY_RUN;
                        } else if run > 5 {
                            score += 1;
                        }
                    } else {
                        push_run(size, run, &mut history);
                        if !color {
                            score += finder_like(&history) * PENALTY_FINDER;
                        }
                        color = at(i);
                        run = 1;
                    }
                }
                if color {
                    push_run(size, run, &mut history);
                    run = 0;
                }
                push_run(size, run + size as i32, &mut history);
                score += finder_like(&history) * PENALTY_FINDER;
            }
        }
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let color = self.dark(x, y);
                if color == self.dark(x + 1, y)
                    && color == self.dark(x, y + 1)
                    && color == self.dark(x + 1, y + 1)
                {
                    score += PENALTY_BLOCK;
                }
            }
        }
        let dark = self.modules.iter().filter(|&&dark| dark).count() as i32;
        let total = (size * size) as i32;
        let steps = ((dark * 20 - total * 10).abs() + total - 1) / total - 1;
        score + steps * PENALTY_BALANCE
    }
}

fn push_run(size: usize, mut run: i32, history: &mut [i32; 7]) {
    if history[0] == 0 {
        run += size as i32;
    }
    history.copy_within(0..6, 1);
    history[0] = run;
}

fn finder_like(history: &[i32; 7]) -> i32 {
    let n = history[1];
    let core =
        n > 0 && history[2] == n && history[3] == n * 3 && history[4] == n && history[5] == n;
    i32::from(core && history[0] >= n * 4 && history[6] >= n)
        + i32::from(core && history[6] >= n * 4 && history[0] >= n)
}

fn masked(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (x + y).is_multiple_of(3),
        4 => (x / 3 + y / 2).is_multiple_of(2),
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3).is_multiple_of(2),
        _ => ((x + y) % 2 + x * y % 3).is_multiple_of(2),
    }
}

pub fn alignment_positions(version: usize) -> Vec<usize> {
    if version == 1 {
        return Vec::new();
    }
    let count = version / 7 + 2;
    let step = if version == 32 {
        26
    } else {
        (version * 4 + count * 2 + 1) / (count * 2 - 2) * 2
    };
    let size = version * 4 + 17;
    let mut positions: Vec<usize> = (0..count - 1).map(|i| size - 7 - i * step).collect();
    positions.push(6);
    positions.reverse();
    positions
}

pub fn raw_data_modules(version: usize) -> usize {
    let mut modules = (16 * version + 128) * version + 64;
    if version >= 2 {
        let count = version / 7 + 2;
        modules -= (25 * count - 10) * count - 55;
        if version >= 7 {
            modules -= 36;
        }
    }
    modules
}

pub fn data_codewords(version: usize) -> usize {
    raw_data_modules(version) / 8
        - ECC_CODEWORDS_PER_BLOCK[version] * ERROR_CORRECTION_BLOCKS[version]
}

fn count_bits(version: usize) -> usize {
    if version <= 9 { 8 } else { 16 }
}

pub fn capacity(version: usize) -> usize {
    (data_codewords(version) * 8 - 4 - count_bits(version)) / 8
}

pub fn version_for(len: usize) -> Option<usize> {
    (MIN_VERSION..=MAX_VERSION).find(|&version| capacity(version) >= len)
}

fn data_bits(text: &[u8], version: usize) -> Vec<u8> {
    fn push(value: usize, len: usize, bits: &mut Vec<bool>) {
        for i in (0..len).rev() {
            bits.push((value >> i) & 1 != 0);
        }
    }
    let mut bits: Vec<bool> = Vec::new();
    push(0b0100, 4, &mut bits);
    push(text.len(), count_bits(version), &mut bits);
    for &byte in text {
        push(usize::from(byte), 8, &mut bits);
    }
    let room = data_codewords(version) * 8;
    let terminator = (room - bits.len()).min(4);
    push(0, terminator, &mut bits);
    let pad = (8 - bits.len() % 8) % 8;
    push(0, pad, &mut bits);
    let mut bytes: Vec<u8> = bits
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0u8, |acc, &bit| (acc << 1) | u8::from(bit))
        })
        .collect();
    let mut filler = [0xEC, 0x11].into_iter().cycle();
    while bytes.len() < data_codewords(version) {
        bytes.extend(filler.next());
    }
    bytes
}

fn gf_multiply(x: u8, y: u8) -> u8 {
    let mut z: u8 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x1D);
        z ^= ((y >> i) & 1) * x;
    }
    z
}

fn rs_divisor(degree: usize) -> Vec<u8> {
    let mut result = vec![0u8; degree];
    result[degree - 1] = 1;
    let mut root: u8 = 1;
    for _ in 0..degree {
        for j in 0..degree {
            result[j] = gf_multiply(result[j], root);
            if j + 1 < degree {
                result[j] ^= result[j + 1];
            }
        }
        root = gf_multiply(root, 0x02);
    }
    result
}

fn rs_remainder(data: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; divisor.len()];
    for &byte in data {
        let factor = byte ^ result.remove(0);
        result.push(0);
        for (out, &coefficient) in result.iter_mut().zip(divisor) {
            *out ^= gf_multiply(coefficient, factor);
        }
    }
    result
}

fn interleave(data: &[u8], version: usize) -> Vec<u8> {
    let blocks = ERROR_CORRECTION_BLOCKS[version];
    let ecc_len = ECC_CODEWORDS_PER_BLOCK[version];
    let raw = raw_data_modules(version) / 8;
    let short_blocks = blocks - raw % blocks;
    let short_len = raw / blocks;
    let divisor = rs_divisor(ecc_len);
    let mut parts: Vec<Vec<u8>> = Vec::with_capacity(blocks);
    let mut taken = 0;
    for i in 0..blocks {
        let len = short_len - ecc_len + usize::from(i >= short_blocks);
        let mut block = data[taken..taken + len].to_vec();
        taken += len;
        let ecc = rs_remainder(&block, &divisor);
        if i < short_blocks {
            block.push(0);
        }
        block.extend(ecc);
        parts.push(block);
    }
    let mut out = Vec::with_capacity(raw);
    for i in 0..parts[0].len() {
        for (j, block) in parts.iter().enumerate() {
            if i != short_len - ecc_len || j >= short_blocks {
                out.push(block[i]);
            }
        }
    }
    out
}

pub fn encode(text: &str) -> Option<QrCode> {
    let bytes = text.as_bytes();
    let version = version_for(bytes.len())?;
    let codewords = interleave(&data_bits(bytes, version), version);
    let mut code = QrCode::blank(version);
    code.draw_function_patterns();
    code.draw_codewords(&codewords);
    let mut best = (i32::MAX, 0u8);
    for mask in 0..8u8 {
        code.apply_mask(mask);
        code.draw_format_bits(mask);
        let score = code.penalty();
        if score < best.0 {
            best = (score, mask);
        }
        code.apply_mask(mask);
    }
    code.mask = best.1;
    code.apply_mask(best.1);
    code.draw_format_bits(best.1);
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacities_match_the_medium_level_table() {
        let bytes: Vec<usize> = [1, 2, 3, 4, 5, 10, 20, 40]
            .into_iter()
            .map(capacity)
            .collect();
        assert_eq!(bytes, [14, 26, 42, 62, 84, 213, 666, 2331]);
        assert_eq!(version_for(14), Some(1));
        assert_eq!(version_for(15), Some(2));
        assert_eq!(version_for(2332), None);
    }

    #[test]
    fn alignment_patterns_sit_where_the_standard_puts_them() {
        assert_eq!(alignment_positions(1), Vec::<usize>::new());
        assert_eq!(alignment_positions(2), [6, 18]);
        assert_eq!(alignment_positions(7), [6, 22, 38]);
        assert_eq!(alignment_positions(14), [6, 26, 46, 66]);
        assert_eq!(alignment_positions(32), [6, 34, 60, 86, 112, 138]);
        assert_eq!(alignment_positions(36), [6, 24, 50, 76, 102, 128, 154]);
    }

    #[test]
    fn a_short_address_has_three_finders_timing_and_the_dark_module() {
        let code = encode("https://ardia.dev/").expect("fits");
        assert_eq!((code.version, code.size), (2, 25));
        for (cx, cy) in [(3, 3), (21, 3), (3, 21)] {
            assert!(code.dark(cx, cy));
            assert!(!code.dark(cx + 2, cy));
            assert!(code.dark(cx + 3, cy));
        }
        assert!(!code.dark(7, 0));
        for i in 8..17 {
            assert_eq!(code.dark(i, 6), i % 2 == 0);
            assert_eq!(code.dark(6, i), i % 2 == 0);
        }
        assert!(code.dark(8, code.size - 8));
    }

    #[test]
    fn both_format_copies_carry_the_same_bits() {
        let code = encode("https://www.example.com/some/long/path?q=1").expect("fits");
        let size = code.size;
        let mut first = Vec::new();
        for i in 0..=5 {
            first.push(code.dark(8, i));
        }
        first.push(code.dark(8, 7));
        first.push(code.dark(8, 8));
        first.push(code.dark(7, 8));
        for i in 9..15 {
            first.push(code.dark(14 - i, 8));
        }
        let mut second = Vec::new();
        for i in 0..8 {
            second.push(code.dark(size - 1 - i, 8));
        }
        for i in 8..15 {
            second.push(code.dark(8, size - 15 + i));
        }
        assert_eq!(first, second);
    }

    #[test]
    fn reed_solomon_matches_a_known_remainder() {
        let data = [
            0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        assert_eq!(
            rs_remainder(&data, &rs_divisor(10)),
            [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55]
        );
    }

    #[test]
    fn runs_cover_exactly_the_dark_modules() {
        let code = encode("https://news.ycombinator.com/item?id=1").expect("fits");
        let from_runs: usize = code.dark_runs().iter().map(|run| run.2).sum();
        let dark = (0..code.size)
            .flat_map(|y| (0..code.size).map(move |x| (x, y)))
            .filter(|&(x, y)| code.dark(x, y))
            .count();
        assert_eq!(from_runs, dark);
    }
}
