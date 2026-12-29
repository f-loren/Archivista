# Fixture sintetiche XMP/IPTC
Nessun dato reale: immagini raster 40×40 generate con ImageMagick (gradienti),
poi soli metadati fittizi scritti con ExifTool. Le fixture contengono:
- flat_before.jpg/tif: XMP-dc Subject = SYNTH_EMBEDDED_FLAT
- hierarchy_before.jpg/tif: XMP-dc Subject = SYNTH_EMBEDDED_HIER_LEAF;
  XMP-lr HierarchicalSubject = SYNTH_EMBEDDED_HIER|SYNTH_EMBEDDED_HIER_LEAF
- iptc_before.jpg/tif: IPTC Keywords = SYNTH_EMBEDDED_IPTC
- empty.jpg: senza parole; owned_albero.jpg: XMP-dc Subject = albero
- iptc_utf8.jpg e iptc_be.tif: IPTC CodedCharacterSet = UTF8,
  Keywords = Firenze città; TIFF big endian per controllare LONG IPTC.

Si possono rigenerare con `magick -size 40x40 gradient:blue-red -strip file.jpg`
(analogo TIFF; big endian `-define tiff:endian=msb`) e
`exiftool -overwrite_original -XMP-dc:Subject=... file.jpg` ecc.
I test non dipendono da ExifTool o ImageMagick a runtime.
