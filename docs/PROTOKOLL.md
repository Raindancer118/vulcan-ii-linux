# Protokoll ROCCAT Vulcan II (1e7d:2f4e)

Rekonstruiert aus USB-Mitschnitten von Swarm II 1.0.0.66 (Firmware 1.09, Layout DE) und Swarms Profildatei. Mitschnitte liegen in `captures/`, Auswertung mit `tools/decode.py`.

## Interfaces

| Interface | Zweck |
|---|---|
| 0 | Tastatur (Boot-Protokoll) |
| 1 | Maus, Medien und Feature-Reports 0x04–0x13 (Usage-Page 0xFF01) |
| 2 | NKRO-Tastatur |
| 3 | 64-Byte-Output für Direct-Mode-Farben (Usage-Page 0xFF00) |

## Allgemein

- Lange Reports: `[id, länge (1 oder 2 Byte LE), profil, …, prüfsumme LE16]`. Die Prüfsumme ist die Summe aller Bytes davor.
- Profile 0–4. Report 0x05 = `[05 04 aktiv anzahl]`, also z. B. `05 04 02 05` = Profil 3 von 5 aktiv.
- Report 0x04 ist der Status: `01` bereit, `02` im Direct-Mode, `03` direkt nach einem Schreibzugriff. Vor und nach jedem Schreiben auf `01` warten.
- Lesen: zuerst `SET 0x04 [04 profil code 00]`, auf bereit warten, dann `GET` des Reports.

| Code | liefert |
|---|---|
| `a0` | 0x06 normale Ebene |
| `a4` | 0x0b M-Zone |
| `a5` | 0x0c Easy Shift |
| `b0` | 0x11 Beleuchtung |
| `b1` | 0x0f Prüfwert |

Weitere Codes sind offen, `a2` und folgende lassen den Status eine Weile auf nicht bereit.

## Reports

| ID | Länge | Inhalt |
|---|---|---|
| 0x06 | 134 | Tastentabelle: `[06 86 profil ebene]` + 128 HID-Usages in Matrix-Reihenfolge. Ebene 00 normal, 01 Game Mode |
| 0x07 | 11 | Caps-Lock-Funktion, Eintrag `[00 00 0b 0a]` = Easy Shift |
| 0x08 | 1044 | Makro für eine Taste (siehe unten) |
| 0x09 | 9 | Info: Byte 2 Firmware (109 = 1.09), Byte 6 Layout (0 US, 1 DE, 2 UK, 3 FR, 6 JP) |
| 0x0a | 189 | FN-Ebene: 46 Einträge à 4 Byte, erst 23 Sondertasten im Game Mode, dann dieselben 23 mit FN |
| 0x0b | 53 | M-Zone (6 Navigationstasten), 12 Einträge |
| 0x0c | 89 | Easy Shift: 21 Einträge (1–5, Q–T, A–G, Y–B, Leertaste) |
| 0x0d | 16 | Einstellungen, liest und schreibt Swarm beim Start unverändert zurück |
| 0x0e | 5 | `[0e 05 an 00 00]` Direct-Mode |
| 0x0f | 128 | 4-Byte-Prüfwert, Swarm schreibt ihn nach jeder Änderung |
| 0x11 | 377 | Beleuchtung: `[11 79 01 profil effekt tempo helligkeit ? ?]`, ab Byte 9 je LED R,G,B |

Eintrag in 0x0a/0x0b/0x0c: `[00 00 code typ]`. Typ `0c` = HID-Tastatur-Usage, `07` = Makro, `03` = Funktion in Swarm (Software), `08`/`0b` = Gerätefunktionen.

Effekte (Byte 4 in 0x11): `01` Fully Lit, `06` Snake, `07` Breath, `08` Heartbeat, `09` AIMO, `0a` Colorwave, `0b` Custom (Direct), `11` Fade FX, `12` Ripple.

## Makros (0x08)

```
08 14 04 profil taste 01 | Gruppenname (40 B, ASCII) | Makroname (32 B) | 01 00 01 00 | Ereignisse
```

Ereignis `[rest | 0x80 beim Loslassen, usage]`, dazwischen Pause `[00 01 ticks 00]` mit 20-ms-Ticks. Die Restmillisekunden stehen im folgenden Ereignis. Geprüft an 269, 568, 272 und 1572 ms.

## Direct-Mode

7 Output-Reports à 64 Byte auf Interface 3: `[a1 nr …]`, das erste mit Länge 396 (LE bis Firmware 1.15). Farben je LED als R,G,B fortlaufend, 60 Datenbytes pro Paket.

## Firmware-Update

Swarm flasht über Holteks USB-ISP (`USBCmdLib.dll`): `ISP_ResetToIAP` (in den Bootloader), `ISP_SendAuthentication` mit `Command_Key.bin`, `ISP_EraseMass`, `ISP_WriteProgramB`, `ISP_GetTransProgress`, `ISP_CRCCheck`, `ISP_Reset`. Die Firmware-Datei (`fw_V1.09.bin`, 44 KB) ist verschlüsselt, der Bootloader entschlüsselt sie selbst. Das USB-Protokoll der ISP-Befehle ist noch offen.
