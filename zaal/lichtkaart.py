"""Schrijven van RGB9E5-lichtkaarten en verkleinen van voorbeeldbeelden zonder float64-piek."""

import os
import numpy as np


def encodeer_rgb9e5(rgb):
    """Codeert lineaire HDR-RGB (float32) naar 32-bits RGB9E5 (`uint32`), bit-identiek aan de
    float64-referentie maar zonder tussenliggende float64-arrays."""
    a = np.asarray(rgb, dtype=np.float32)
    a = np.clip(
        np.nan_to_num(a, nan=0.0, posinf=65408.0, neginf=0.0),
        np.float32(0.0),
        np.float32(65408.0),
    )
    mx = a.max(-1)
    # frexp geeft voor mx = m * 2^e met m in [0.5, 1.0) exact floor(log2(mx)) + 1 zonder log2-ruis.
    _, ruwe_exp = np.frexp(mx)
    exp = np.where(mx > np.float32(1e-30), ruwe_exp, -15).astype(np.int32) + 15
    exp = np.clip(exp, 0, 31)
    schaal = np.ldexp(np.float32(1.0), exp - 24)
    m = np.floor(mx / schaal + np.float32(0.5))
    exp = np.where(m == 512.0, exp + 1, exp)
    schaal = np.ldexp(np.float32(1.0), exp - 24)
    q = np.clip(np.floor(a / schaal[..., None] + np.float32(0.5)), 0.0, 511.0).astype(np.uint32)
    return q[..., 0] | (q[..., 1] << 9) | (q[..., 2] << 18) | (exp.astype(np.uint32) << 27)


def schrijf_lichtkaart(pad, rgb, blok_rijen=512):
    """RGB9E5: drie getallen met één gedeelde exponent in 32 bits, door de GPU te filteren.
    Kop: magic b'LK95', breedte en hoogte als u32 little-endian; daarna rij voor rij de u32-pixels,
    bovenste rij eerst. Verwerkt de kaart per strook van `blok_rijen` rijen om het piekgeheugen
    laag te houden (~48 MB tijdelijk voor 8192x8192 in plaats van ~4,3 GB in float64)."""
    h, b = rgb.shape[:2]
    with open(pad, "wb") as f:
        f.write(b"LK95")
        f.write(np.array([b, h], "<u4").tobytes())
        for start in range(0, h, blok_rijen):
            strook = encodeer_rgb9e5(rgb[start:start + blok_rijen])
            f.write(strook.astype("<u4", copy=False).tobytes())
    return os.path.getsize(pad)


def verklein_voorbeeld(rgb, max_px=2048):
    """Verkleint een lichtkaart naar hoogstens `max_px` voor het menselijke PNG-voorbeeld."""
    h, b = rgb.shape[:2]
    grootste = max(h, b)
    if max_px <= 0 or grootste <= max_px:
        return rgb
    factor = 1
    while grootste // factor > max_px:
        factor *= 2
    if h % factor == 0 and b % factor == 0:
        return (
            rgb.reshape(h // factor, factor, b // factor, factor, 3)
            .mean(axis=(1, 3), dtype=np.float32)
        )
    return rgb[::factor, ::factor]
