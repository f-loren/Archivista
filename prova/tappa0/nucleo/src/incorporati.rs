//! Che cosa c'è già dentro una foto. Un programma che trova un sidecar accanto legge quello al posto dei metadati
//! incorporati: darktable 5.6.2 perde così parole, titolo, autore, descrizione, diritti, stelle e colore. Quindi accanto
//! a una foto che ne ha non si scrive. Nel dubbio si salta: passa solo ciò che si riconosce come tecnico.
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

pub(crate) const DATI: &str = "hanno già dentro parole, titolo, autore, stelle o altri dati che il sidecar nasconderebbe";
pub(crate) const ILLEGGIBILI: &str = "hanno un formato o metadati che Archivista non sa controllare per intero";

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
/// Oltre questa misura, in tutto, non sono testi messi da una persona: non si caricano in memoria.
const MASSIMO: u64 = 16 << 20;

/// `Err` è il motivo per cui la foto si salta.
type Esito<T = ()> = Result<T, &'static str>;

/// Il motivo per non scrivere un sidecar accanto a questa foto, se c'è.
pub(crate) fn motivo_per_saltare(foto: &Path) -> std::io::Result<Option<&'static str>> {
    let mut f = BufReader::new(std::fs::File::open(foto)?);
    Ok(match foto.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("jpg" | "jpeg") => jpeg(&mut f),
        Some("tif" | "tiff") => tiff(&mut f),
        _ => Err(ILLEGGIBILI),
    }
    .err())
}

fn leggi(r: &mut impl Read, n: u64) -> Esito<Vec<u8>> {
    if n > MASSIMO {
        return Err(ILLEGGIBILI);
    }
    let mut v = vec![0; n as usize];
    r.read_exact(&mut v).map_err(|_| ILLEGGIBILI)?;
    Ok(v)
}

fn jpeg(r: &mut (impl Read + Seek)) -> Esito {
    if leggi(r, 2)? != [0xff, 0xd8] {
        return Err(ILLEGGIBILI);
    }
    let mut photoshop = vec![]; // un blocco lungo continua nel segmento dopo
    loop {
        if leggi(r, 1)? != [0xff] {
            return Err(ILLEGGIBILI);
        }
        let mut m = 0xff;
        while m == 0xff {
            m = leggi(r, 1)?[0];
        }
        if matches!(m, 0x00 | 0x01 | 0xd0..=0xd9) {
            return Err(ILLEGGIBILI);
        }
        let l = leggi(r, 2)?;
        let n = u16::from_be_bytes([l[0], l[1]]).checked_sub(2).ok_or(ILLEGGIBILI)?;
        match m {
            0xda => return risorse(&photoshop), // da qui in poi ci sono i pixel
            0xe1 => {
                let v = leggi(r, n.into())?;
                if let Some(x) = v.strip_prefix(b"http://ns.adobe.com/xap/1.0/\0") {
                    xmp(x)?;
                } else if v.starts_with(b"Exif\0") && v.len() > 6 {
                    tiff(&mut Cursor::new(&v[6..]))?;
                } else {
                    return Err(ILLEGGIBILI);
                }
            }
            0xed => {
                let v = leggi(r, n.into())?;
                if let Some(x) = v.strip_prefix(b"Photoshop 3.0\0") {
                    photoshop.extend_from_slice(x);
                    if photoshop.len() as u64 > MASSIMO {
                        return Err(ILLEGGIBILI);
                    }
                } else if !v.starts_with(b"Adobe_CM\0") {
                    return Err(ILLEGGIBILI);
                }
            }
            _ => {
                r.seek(SeekFrom::Current(n.into())).map_err(|_| ILLEGGIBILI)?;
            }
        }
    }
}

/// Un TIFF, o il blocco EXIF di un JPEG, che ha la stessa forma: tutte le pagine, i sotto-IFD e l'IFD EXIF.
fn tiff(r: &mut (impl Read + Seek)) -> Esito {
    let h = leggi(r, 8)?;
    let le = match &h[..4] {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return Err(ILLEGGIBILI),
    };
    let n2 = |b: &[u8]| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) };
    let n4 = |b: &[u8]| if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) };
    let (mut canon, mut note, mut resta) = (false, false, MASSIMO);
    let (mut coda, mut visti) = (vec![(n4(&h[4..]), true)], vec![]);
    while let Some((inizio, pagina)) = coda.pop() {
        if visti.contains(&inizio) || visti.len() == 64 {
            return Err(ILLEGGIBILI);
        }
        visti.push(inizio);
        r.seek(SeekFrom::Start(inizio.into())).map_err(|_| ILLEGGIBILI)?;
        let n = n2(&leggi(r, 2)?);
        let voci = leggi(r, 12 * u64::from(n))?;
        if pagina {
            let dopo = n4(&leggi(r, 4)?);
            if dopo != 0 {
                coda.push((dopo, true));
            }
        }
        for v in voci.chunks_exact(12) {
            let (tag, tipo) = (n2(v), n2(&v[2..]));
            // un testo di cui non si conosce il significato conta come scritto da una persona; un numero no
            let testo = matches!(tipo, 2 | 129) && !TESTI_TECNICI.contains(&tag);
            if !testo && !matches!(tag, 270 | 271 | 315 | 330 | 700 | 18246 | 18249 | 33432 | 33723 | 34377 | 34665 | 37500 | 37510 | 40091..=40095) {
                continue;
            }
            let misura = match tipo {
                1 | 2 | 6 | 7 | 129 => 1,
                3 | 8 => 2,
                4 | 9 | 13 => 4,
                _ => return Err(ILLEGGIBILI),
            };
            let lungo = misura * u64::from(n4(&v[4..]));
            let d = if lungo <= 4 {
                v[8..8 + lungo as usize].to_vec()
            } else if tag == 37500 {
                vec![]
            } else {
                resta = resta.checked_sub(lungo).ok_or(ILLEGGIBILI)?;
                r.seek(SeekFrom::Start(n4(&v[8..]).into())).map_err(|_| ILLEGGIBILI)?;
                leggi(r, lungo)?
            };
            match tag {
                271 => canon |= d.to_ascii_lowercase().starts_with(b"canon"),
                37500 => note = true,
                330 | 34665 if misura == 4 => coda.extend(d.chunks_exact(4).map(|o| (n4(o), false))),
                330 | 34665 => return Err(ILLEGGIBILI),
                700 => xmp(&d)?,
                33723 => iptc(&d)?,
                34377 => risorse(&d)?,
                18246 | 18249 => return Err(DATI), // le stelle, anche zero
                // descrizione, autore, diritti, commento (dopo la codifica), parole di Windows, altri testi: vuoti non contano
                _ => {
                    let d = [b"ASCII\0\0\0", b"UNICODE\0", b"JIS\0\0\0\0\0"].iter().find_map(|c| d.strip_prefix(*c)).unwrap_or(&d);
                    if d.iter().any(|b| !matches!(b, 0 | b' ')) {
                        return Err(DATI);
                    }
                }
            }
        }
    }
    // darktable prende l'autore anche dal nome del proprietario nelle note Canon, che qui non si leggono
    if canon && note { Err(ILLEGGIBILI) } else { Ok(()) }
}

/// Le risorse Photoshop: dentro possono esserci IPTC e XMP.
fn risorse(mut b: &[u8]) -> Esito {
    while b.iter().any(|x| *x != 0) {
        let nome = 1 + usize::from(*b.get(6).ok_or(ILLEGGIBILI)?);
        if !b.starts_with(b"8BIM") {
            return Err(ILLEGGIBILI);
        }
        let id = u16::from_be_bytes([b[4], b[5]]);
        b = b.get(6 + nome.next_multiple_of(2)..).ok_or(ILLEGGIBILI)?;
        let n = u32::from_be_bytes(b.get(..4).ok_or(ILLEGGIBILI)?.try_into().unwrap()) as usize;
        let d = b[4..].get(..n).ok_or(ILLEGGIBILI)?;
        match id {
            0x0404 => iptc(d)?,
            0x0424 => xmp(d)?,
            0x0422 | 0x0423 => return Err(ILLEGGIBILI), // EXIF: sta nei file di Photoshop, non in JPEG e TIFF
            _ => {}
        }
        b = b[4..].get(n.next_multiple_of(2)..).unwrap_or_default();
    }
    Ok(())
}

fn iptc(mut b: &[u8]) -> Esito {
    while b.iter().any(|x| *x != 0) {
        let (h, resto) = b.split_at_checked(5).ok_or(ILLEGGIBILI)?;
        let n = u16::from_be_bytes([h[3], h[4]]);
        if h[0] != 0x1c || n & 0x8000 != 0 {
            return Err(ILLEGGIBILI);
        }
        let d;
        (d, b) = resto.split_at_checked(n.into()).ok_or(ILLEGGIBILI)?;
        // tecnici: la busta (serie 1), la versione, le date e le ore
        if !d.is_empty() && !matches!((h[1], h[2]), (1, _) | (2, 0 | 55 | 60 | 62 | 63)) {
            return Err(DATI);
        }
    }
    Ok(())
}

fn xmp(b: &[u8]) -> Esito {
    // il lettore XML confronta ogni attributo con tutti gli altri: un blocco enorme lo terrebbe occupato per ore
    if b.len() > 256 << 10 {
        return Err(ILLEGGIBILI);
    }
    let t = std::str::from_utf8(b).map_err(|_| ILLEGGIBILI)?.trim_matches(['\0', '\u{feff}']);
    if t.trim().is_empty() {
        return Ok(());
    }
    let doc = roxmltree::Document::parse(t).map_err(|_| ILLEGGIBILI)?;
    let mut rdf = doc.descendants().filter(|n| n.has_tag_name((RDF, "RDF")));
    let (Some(radice), None) = (rdf.next(), rdf.next()) else { return Err(ILLEGGIBILI) };
    for d in radice.children().filter(|n| n.is_element()) {
        if !d.has_tag_name((RDF, "Description")) {
            return Err(ILLEGGIBILI);
        }
        let elementi = d.children().filter(|n| n.is_element()).map(|n| (n.tag_name().namespace(), n.tag_name().name()));
        if !d.attributes().map(|a| (a.namespace(), a.name())).chain(elementi).all(|(ns, nome)| tecnica(ns.unwrap_or(""), nome)) {
            return Err(DATI);
        }
    }
    Ok(())
}

/// Le proprietà XMP che un sidecar può coprire senza che si perda ciò che ha scritto una persona.
// shortcut: le impostazioni di sviluppo (`crs:`, `darktable:`) e le stelle contano come dati, quindi si saltano anche molte
// esportazioni; quando il sidecar nuovo saprà copiarle, qui si potranno ammettere.
fn tecnica(ns: &str, nome: &str) -> bool {
    match ns {
        "" | RDF => nome == "about",
        "http://ns.adobe.com/xap/1.0/" => matches!(nome, "CreatorTool" | "CreateDate" | "ModifyDate" | "MetadataDate"),
        "http://purl.org/dc/elements/1.1/" => nome == "format",
        "http://ns.adobe.com/photoshop/1.0/" => matches!(nome, "ColorMode" | "ICCProfile" | "DateCreated" | "LegacyIPTCDigest"),
        "http://ns.adobe.com/xap/1.0/mm/" | "http://ns.adobe.com/tiff/1.0/" | "http://ns.adobe.com/exif/1.0/" | "http://ns.adobe.com/exif/1.0/aux/" | "http://cipa.jp/exif/1.0/" => {
            TECNICHE.split_whitespace().any(|t| t == nome)
        }
        _ => false,
    }
}

/// I campi EXIF di testo che scrivono la fotocamera, lo scanner o il programma: marca, modello, programma, date e ore,
/// computer, numeri di serie, obiettivo, identificativo dell'immagine.
const TESTI_TECNICI: [u16; 18] = [271, 272, 305, 306, 316, 36867, 36868, 36880, 36881, 36882, 37520, 37521, 37522, 42016, 42033, 42035, 42036, 42037];

/// I nomi XMP che fanno la stessa cosa, negli spazi `xmpMM`, `tiff`, `exif`, `aux` ed `exifEX`.
const TECNICHE: &str = "DocumentID InstanceID OriginalDocumentID DerivedFrom History RenditionClass \
    Make Model Software DateTime Orientation ImageWidth ImageLength BitsPerSample Compression PhotometricInterpretation SamplesPerPixel \
    PlanarConfiguration XResolution YResolution ResolutionUnit YCbCrPositioning YCbCrSubSampling YCbCrCoefficients WhitePoint \
    PrimaryChromaticities ReferenceBlackWhite TransferFunction NativeDigest \
    ExifVersion FlashpixVersion ColorSpace ComponentsConfiguration CompressedBitsPerPixel PixelXDimension PixelYDimension \
    DateTimeOriginal DateTimeDigitized ExposureTime FNumber ExposureProgram ISOSpeedRatings ShutterSpeedValue ApertureValue \
    BrightnessValue ExposureBiasValue MaxApertureValue SubjectDistance MeteringMode LightSource Flash FocalLength \
    FocalPlaneXResolution FocalPlaneYResolution FocalPlaneResolutionUnit SensingMethod FileSource SceneType CFAPattern CustomRendered \
    ExposureMode WhiteBalance DigitalZoomRatio FocalLengthIn35mmFilm SceneCaptureType GainControl Contrast Saturation Sharpness \
    SubjectDistanceRange ImageUniqueID \
    Lens LensInfo LensID LensMake LensModel LensSerialNumber LensSpecification SerialNumber BodySerialNumber ImageNumber \
    FlashCompensation Firmware ApproximateFocusDistance PhotographicSensitivity SensitivityType RecommendedExposureIndex \
    StandardOutputSensitivity OffsetTime OffsetTimeOriginal OffsetTimeDigitized Gamma InteroperabilityIndex";
