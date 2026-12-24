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
        let oppervlak = (deel * deel) as u32;
        let gebruikte_breedte = b * deel;
        let mut rijen_som = vec![0u32; b];
        for y in 0..h {
            rijen_som.fill(0);
            let ry = y * deel;
            for j in 0..deel {
                let start = (ry + j) * self.breedte;
                let rij = &self.grijs[start..start + gebruikte_breedte];
                for (som, vak) in rijen_som.iter_mut().zip(rij.chunks_exact(deel)) {
                    let mut s = 0u32;
                    for &p in vak {
                        s += u32::from(p);
                    }
                    *som += s;
                }
            }
            uit.extend(rijen_som.iter().map(|&som| (som / oppervlak) as u8));
        }
        Beeld::nieuw(b, h, uit)
    }
}
