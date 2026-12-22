/// Een beeld in grijs, rij voor rij.
#[derive(Clone)]
pub struct Beeld {
    pub breedte: usize,
    pub hoogte: usize,
    pub grijs: Vec<u8>,
}

impl Beeld {
    pub fn nieuw(breedte: usize, hoogte: usize, grijs: Vec<u8>) -> Self {
        assert_eq!(grijs.len(), breedte * hoogte, "een byte per pixel");
        Beeld { breedte, hoogte, grijs }
    }

    #[inline]
    pub fn op(&self, x: usize, y: usize) -> f32 {
        f32::from(self.grijs[y * self.breedte + x])
    }

    /// De waarde tussen de pixels in; (0,5, 0,5) is het midden van de eerste pixel.
    #[inline]
    pub fn tussen(&self, x: f32, y: f32) -> Option<f32> {
        let (x, y) = (x - 0.5, y - 0.5);
        if !(x >= 0.0 && y >= 0.0 && x < (self.breedte - 1) as f32 && y < (self.hoogte - 1) as f32) {
            return None;
        }
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let rij = j * self.breedte + i;
        let g = &self.grijs;
        let boven = f32::from(g[rij]) * (1.0 - fx) + f32::from(g[rij + 1]) * fx;
        let onder = f32::from(g[rij + self.breedte]) * (1.0 - fx) + f32::from(g[rij + self.breedte + 1]) * fx;
        Some(boven * (1.0 - fy) + onder * fy)
    }

    /// Het gemiddelde per vak van `deel` bij `deel` pixels.
    pub fn verklein(&self, deel: usize) -> Beeld {
        let (b, h) = (self.breedte / deel, self.hoogte / deel);
        let mut uit = Vec::with_capacity(b * h);
        for y in 0..h {
            for x in 0..b {
                let som: u32 = (0..deel)
                    .map(|j| {
                        let begin = (y * deel + j) * self.breedte + x * deel;
                        self.grijs[begin..begin + deel].iter().map(|v| u32::from(*v)).sum::<u32>()
                    })
                    .sum();
                uit.push((som / (deel * deel) as u32) as u8);
            }
        }
        Beeld::nieuw(b, h, uit)
    }
}
