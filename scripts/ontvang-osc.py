#!/usr/bin/env python3
"""Ontvang de beeldsignalen. Zonder --midi maakt dit script alleen een log."""
import argparse
import json
import socket
import struct
import time
from contextlib import nullcontext

CONTROLLERS = {"stap": 20, "zetels": 21, "meerderheid": 22, "paneel": 23}


def lees(pakket):
    adres, _, _ = pakket.partition(b"\0")
    na = (len(adres) + 4) & ~3
    if len(pakket) != na + 20 or pakket[na:na + 4] != b",hh\0":
        raise ValueError("onverwacht formaat")
    naam = adres.decode("ascii").removeprefix("/uitslag/")
    if not adres.startswith(b"/uitslag/") or naam not in CONTROLLERS:
        raise ValueError("onbekend signaal")
    nummer, beeld = struct.unpack(">qq", pakket[na + 4:])
    return naam, nummer, beeld


def midi(naam):
    # MIDI CC op kanaal 1. De tafel kiest zelf een actie en klank.
    return bytes([0xB0, CONTROLLERS[naam], 127, 0xB0, CONTROLLERS[naam], 0])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--adres", default="127.0.0.1")
    parser.add_argument("--poort", default=9000, type=int)
    parser.add_argument("--midi", help="bestaande raw MIDI-uitgang, bijvoorbeeld /dev/snd/midiC2D0")
    parser.add_argument("--eenmaal", action="store_true")
    parser.add_argument("--zelftest", action="store_true")
    args = parser.parse_args()
    if args.zelftest:
        assert lees(b"/uitslag/stap\0\0\0,hh\0" + struct.pack(">qq", 12, 150)) == ("stap", 12, 150)
        assert midi("meerderheid") == bytes([176, 22, 127, 176, 22, 0])
        return
    if args.midi:
        import os
        import stat
        if not stat.S_ISCHR(os.stat(args.midi).st_mode):
            parser.error("--midi vereist een apparaat")
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as ontvanger, (
            open(args.midi, "wb", buffering=0) if args.midi else nullcontext()) as tafel:
        ontvanger.bind((args.adres, args.poort))
        while True:
            pakket, van = ontvanger.recvfrom(1024)
            try:
                naam, nummer, beeld = lees(pakket)
            except ValueError:
                continue
            print(json.dumps(dict(tijd_ns=time.time_ns(), van=van, naar=ontvanger.getsockname(),
                                  signaal=naam, nummer=nummer, beeld=beeld, cc=CONTROLLERS[naam])), flush=True)
            if tafel:
                tafel.write(midi(naam))
            if args.eenmaal:
                return


if __name__ == "__main__":
    main()
