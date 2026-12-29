# Installeren op de studiomachines

Drie machines op het studionetwerk, zonder Docker en zonder Tailscale (zie de uitzondering in [AGENTS.md](../AGENTS.md)):

| Machine | Wat draait er | Opstartbestand |
|---|---|---|
| **Regie-pc** | de server, de Renderer Voorbeeld, de gamepad | `uitslagavond-server.service`, `uitslagavond-voorbeeld.service` |
| **Beeldmachine Ether** | de Renderer Ether, randloos op volledig scherm via HDMI | `uitslagavond-renderer@ether.service` |
| **Beeldmachine Reserve** | de Renderer Reserve, net zo | `uitslagavond-renderer@reserve.service` |

De laptops van de Regie openen het dashboard op `http://<regie-pc>:7400/`. Alle programma's zijn systemd user units: ze draaien als de gewone gebruiker `uitslagavond`, starten met de pc en starten opnieuw als ze stoppen. Het logboek lees je met `journalctl --user -u 'uitslagavond-*' -f`.

## 1. Eén pakket maken

De bouwmachine heeft Rust (stable), Node 24, Python 3.9 of hoger, `curl`, `jq`, `libwayland-dev`, `libxkbcommon-dev`, `libudev-dev` en de Slang-compiler van heaven-engine nodig. Die zet je één keer klaar met `python3 tools/setup.py --no-dlss` uit een checkout van [heaven-engine](https://github.com/wimjan123/heaven). Voor de beeldproeven heeft de bouwmachine ook een videokaart met Vulkan 1.3, ray queries en mesh shaders nodig, net als de studiomachines. Software-Vulkan werkt niet.

Het script test de gebouwde server en Renderer en draait de uitgebreide beeldproeven vóór het inpakken. Daarna tekent het nog een beeld met het pakket zelf, met een lege cache. Bij een fout stopt het zonder een nieuw pakket te schrijven. `ZONDER_BEELDPROEF=1` slaat beide over, bijvoorbeeld op een bouwmachine zonder videokaart; gebruik zo'n pakket niet voor een uitzending voordat je het op een studiomachine hebt gecontroleerd. Voor de extra proeven met de echte Zaal stel je `UITSLAGAVOND_ZAAL` in op het absolute pad van het zaalpakket. De serverproef gebruikt lokaal poort 7400. Kies met `POORT` een vrije poort als die bezet is.

```sh
uitrol/maak-pakket.sh ~/pakketten     # geeft uitslagavond-tv-<versie>-linux-x86_64.tar.gz
```

In het pakket staan naast de programma's de bestanden die de Renderer bij het starten leest. Laat ze bij elkaar staan:

| Map | Inhoud |
|---|---|
| `bin/` | `uitslagavond-server` en `uitslagavond-renderer` |
| `shaders/app`, `shaders/engine` | de shaders van de Renderer en van heaven-engine |
| `assets/` | de kleurtabellen `agx.heav` en `film.heav` |
| `sdk/` | de Slang-compiler; de opstartbestanden wijzen `HEAVEN_SDK` ernaar |
| `dashboard/`, `start/`, `linux/` | het dashboard, de startbestanden en de opstartbestanden |

Start je de Renderer met de hand, geef dan `HEAVEN_SDK=~/uitslagavond/programma/sdk` mee.

Gebruik **hetzelfde pakket op alle drie de machines**: de server weigert een Renderer met een andere versie. Bouw op Ubuntu 24.04 of 26.04, niet op een nieuwer systeem, anders vraagt het programma een nieuwere glibc dan Ubuntu 26.04 heeft.

## 2. Ubuntu 26.04 klaarzetten (elke machine)

1. Installeer **Ubuntu 26.04 LTS Desktop** (GNOME op Wayland) met een gebruiker `uitslagavond`.
2. Videokaart: `sudo ubuntu-drivers install`, herstart, en kijk met `nvidia-smi` of de kaart er is. De Renderer heeft een kaart met Vulkan 1.3, ray queries en mesh shaders nodig, zoals een Nvidia RTX.
3. **Automatisch inloggen**: Instellingen, Systeem, Gebruikers, Automatisch inloggen aan. De Renderers op de beeldmachines hebben de GNOME-sessie nodig.
4. Geen zwart scherm, slot of meldingen tijdens de uitzending (als `uitslagavond`):

   ```sh
   gsettings set org.gnome.desktop.session idle-delay 0
   gsettings set org.gnome.desktop.screensaver lock-enabled false
   gsettings set org.gnome.desktop.notifications show-banners false
   gsettings set org.gnome.settings-daemon.plugins.power sleep-inactive-ac-type nothing
   ```

5. Geen updates op de dag van de uitzending: `sudo systemctl disable --now unattended-upgrades apt-daily.timer apt-daily-upgrade.timer` en `sudo snap refresh --hold`. Werk de machines een paar dagen vooraf bij en zet het daarna weer zo.
6. Geef de regie-pc een vast adres op het studionetwerk (Instellingen, Netwerk). Staat de firewall aan, open dan poort 7400: `sudo ufw allow 7400/tcp`.

## 3. Regie-pc

```sh
tar -xzf uitslagavond-tv-<versie>-linux-x86_64.tar.gz
uitslagavond-tv-<versie>-linux-x86_64/installeer.sh regie
```

Dat zet het programma in `~/uitslagavond/programma`, maakt `~/uitslagavond/data` (de Stand en het logboek) en `~/uitslagavond/zaal`, schrijft de instellingen naar `~/.config/uitslagavond/omgeving` met een **nieuwe willekeurige sleutel**, en start de server en de Renderer Voorbeeld. Daarna:

- **Starten zonder inlog**: het script zet `loginctl enable-linger` aan; lukt dat niet, dan zegt het welk `sudo`-commando nodig is. Dan start de server ook als niemand is ingelogd.
- **Gamepad** (Xbox-controller met snoer, zie #44): de server leest hem, niet de browser.

  ```sh
  sudo cp ~/uitslagavond/programma/linux/71-uitslagavond-gamepad.rules /etc/udev/rules.d/
  sudo udevadm control --reload && sudo udevadm trigger
  sudo usermod -aG plugdev uitslagavond     # daarna opnieuw opstarten
  ```

  Ubuntu geeft een gamepad al aan wie is ingelogd. De regel geeft hem ook aan de groep `plugdev`, zodat de server hem leest als niemand is ingelogd.
- **Cijfers en Stoelenplan**: het pakket heeft in `start/` de uitslag van 2025 en het Stoelenplan. De server leest ze en schrijft in het Stoelenplan, dus kopieer ze eenmalig naast de data, zodat een nieuwe versie ze niet overschrijft:

  ```sh
  cp ~/uitslagavond/programma/start/uitslag-tk2025.json ~/uitslagavond/cijfers.json
  cp ~/uitslagavond/programma/start/tk2025.json ~/uitslagavond/stoelenplan.json
  ```

  Zet dan in de instellingen `UITSLAGAVOND_SERVER_OPTIES=--invoer /home/uitslagavond/uitslagavond/cijfers.json --stoelenplan /home/uitslagavond/uitslagavond/stoelenplan.json` en herstart met `systemctl --user restart uitslagavond-server`.
- **De Zaal** voor het Voorbeeld: zie stap 5.
- Controle: `systemctl --user status uitslagavond-server`, en open `http://<regie-pc>:7400/` op een laptop. De sleutel voor het dashboard staat in `~/.config/uitslagavond/omgeving`.

## 4. Beeldmachine (Ether of Reserve)

1. Sluit de HDMI-uitgang aan op de omzetter naar SDI (of de mixer). Zet in Instellingen, Beeldschermen die uitgang op **1920 x 1080, 50 Hz, schaal 100%**. Gebruik bij voorkeur alleen die uitgang.
2. Installeer met de sleutel van de regie-pc, zodat hij op alle machines gelijk is:

   ```sh
   tar -xzf uitslagavond-tv-<versie>-linux-x86_64.tar.gz
   UITSLAGAVOND_SLEUTEL='<sleutel van de regie-pc>' uitslagavond-tv-<versie>-linux-x86_64/installeer.sh ether   # of reserve
   ```

3. Zet in `~/.config/uitslagavond/omgeving`:
   - `UITSLAGAVOND_SERVER=<adres van de regie-pc>:7400`
   - `UITSLAGAVOND_MONITOR`: `hoofdscherm`, een nummer of de naam van de aansluiting, zoals `HDMI-A-1`. De Renderer noemt bij de start alle monitors in het logboek (`monitor 0: HDMI-A-1, 1920x1080, 50 Hz`). Is die monitor er nog niet (de omzetter staat uit), dan komt de Renderer op het hoofdscherm en gaat hij over zodra de monitor er is.
   - `UITSLAGAVOND_BEELDFORMAAT`: standaard `1080p50`. Vraagt de mixer iets anders, zoals `720p50` of `1080p59.94`, zet het hier en in de scherminstellingen.
4. Herstart met `systemctl --user restart 'uitslagavond-renderer@*'`, of log opnieuw in.

De Ether en Reserve berekenen de Zaal standaard op 1920 × 1080 voor 50 beelden per seconde. Bij een groter schermformaat tekenen ze op die hogere resolutie. Bij een 720p-mixer verkleinen ze het eindbeeld. De kleine monitors in de Regie krijgen hun beeld van het Voorbeeld. Controleer fijne details en het tempo op de echte uitgangen.

De Renderer draait randloos op volledig scherm, met vsync (`Fifo`), zonder muispijl. Staat het scherm niet in het Beeldformaat (een andere maat of 60 Hz in plaats van 50 Hz), dan staat dat als fout in het logboek: `het scherm ververst op 60 Hz, het Beeldformaat 1080p50 vraagt 50 Hz`. De Renderer tekent dan wel, maar de mixer krijgt het verkeerde beeld.

**Start elke nieuwe versie ruim voor de uitzending een keer, met de Zaal erbij.** De eerste keer vertaalt de Renderer zijn shaders en bewaart ze in `~/.cache/uitslagavond-tv`; dat kan tientallen seconden duren. Ook een nieuw gekopieerde Zaal start de eerste keer langzamer, want de Renderer comprimeert de vormen en texturen dan opnieuw. Hij schrijft daarvoor in de map van de Zaal. Daarna start hij snel.

## 5. De Zaal op een machine zetten

Het zaalpakket staat niet in Git, zie [zaal/README.md](../zaal/README.md). Maak hem één keer en zet **dezelfde Zaal** op alle drie de machines, zodat Ether, Reserve en Voorbeeld hetzelfde beeld tekenen.

1. Maak hem op een machine met Blender 5.2, Rust en Python met NumPy en Pillow: `ZAAL_MODEL=/pad/naar/model zaal/maak.sh /pad/naar/zaal` (het model is niet openbaar). Een videokaart is daarvoor niet nodig. Een Zaal van een versie met `lichtkaart.bin` werkt niet meer.
2. Kopieer de map naar elke machine: `rsync -a /pad/naar/zaal/ uitslagavond@<machine>:uitslagavond/zaal/` (of met een USB-stick).
3. Controleer op elke machine of hij gelijk is aan het origineel: `~/uitslagavond/programma/controleer-zaal.sh ~/uitslagavond/zaal`. Elke regel moet `goed` zijn.
4. Haal in `~/.config/uitslagavond/omgeving` het `#` weg voor `UITSLAGAVOND_ZAAL` en herstart de Renderer. Zonder Zaal tekent hij alleen de graphics op een effen achtergrond; staat de regel aan terwijl de map leeg is, dan stopt de Renderer meteen (en start steeds opnieuw).

## 6. Bijwerken en terugzetten

Installeer een nieuw pakket met hetzelfde commando, op alle machines. De Stand, de Zaal en de instellingen blijven staan; de vorige versie staat in `~/uitslagavond/programma.vorige`. Terugzetten:

```sh
mv ~/uitslagavond/programma ~/uitslagavond/programma.kapot
mv ~/uitslagavond/programma.vorige ~/uitslagavond/programma
systemctl --user restart 'uitslagavond-*'
```

## 7. Reserve: Windows

Werkt Ubuntu niet op een beeldmachine, dan is Windows 11 LTSC de reserve (#19). CI controleert alleen of de server en de Renderer op Windows **bouwen** (check **Windows-build (Vulkan)**). Ook daar tekent de Renderer met Vulkan, via de driver van de videokaart. **Of hij daar draait, is niet geprobeerd.** Het pakket van `maak-pakket.sh` is alleen voor Linux, dus de Slang-compiler moet er op Windows apart bij komen.

- Bouwen op Windows: `cargo build --release -p server` en `cargo build --release -p renderer`.
- Starten met de pc: een snelkoppeling in `shell:startup` naar
  `uitslagavond-renderer.exe --rol reserve --volledig-scherm --server <regie-pc>:7400`, met `UITSLAGAVOND_SLEUTEL` en `UITSLAGAVOND_ZAAL` als omgevingsvariabelen van de gebruiker.
- Zet in Windows de uitgang op 1920 x 1080, 50 Hz, en zet updates en meldingen uit.

Er is geen installatiescript voor Windows en het is nog niet op een echte Windows-pc geprobeerd.

## Wat getest is

Deze proeven zijn gedaan met de vorige Renderer, op Bevy. Herhaal ze met het eerste pakket op heaven-engine.

- **Ubuntu 26.04.1 zonder scherm** (de cloud-image van Ubuntu, geboot met `systemd-nspawn` en systemd 259 als init, zonder netwerk naar buiten): `installeer.sh regie` als gewone gebruiker; de server en de Renderer Voorbeeld starten, ook na een herstart zonder inlog; de server weigert zonder sleutel (401), geeft met sleutel de Stand (200) en het dashboard; met de startbestanden leest hij de cijfers en het Stoelenplan in (logboek: `LeesInvoer`, `LeesStoelenplan`); `systemctl --user stop` stopt hem netjes; `systemd-analyze --user verify` vindt niets. Het Voorbeeld tekende daar met software-Vulkan (Mesa, zoals op Ubuntu Desktop), zonder Zaal.
- **`installeer.sh ether`** zet de Renderer aan voor de GNOME-sessie; zonder sessie blijft hij uit, zoals bedoeld.
- **Volledig scherm** in een X-server zonder scherm (Xvfb, 1920 x 1080) op een Nvidia-kaart: randloos over het hele scherm, zonder muispijl, met de lijst van monitors en de melding over de verversing in het logboek.
- **Niet getest**: GNOME op Wayland met een echt scherm, de gamepad en de udev-regel op echte hardware, de Nvidia-driver van Ubuntu 26.04, Windows. Vsync op een echte HDMI-uitgang van 50 Hz en de mixer komen in #66 en #68.
