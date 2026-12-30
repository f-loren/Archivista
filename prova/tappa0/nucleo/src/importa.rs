//! Importa (SPEC §4.2-4.5, §5): legge la scheda in sola lettura, propone i tagli fra i blocchi, sceglie le cartelle,
//! copia con verifica sha256 nell'archivio e nella copia di sicurezza e tiene il registro degli scatti importati
//! e di quelli lasciati fuori. La scheda non si scrive mai (regola 3); nessun file si sovrascrive (regola 2).
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

const RAW: &[&str] = &["nef", "nrw", "cr2", "cr3", "arw", "raf", "dng", "orf", "rw2", "pef", "srw", "3fr", "iiq"];
const FOTO: &[&str] = &["jpg", "jpeg", "tif", "tiff", "heic", "heif", "png"];
const VIDEO: &[&str] = &["mov", "mp4", "m4v", "avi", "mts"];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Pellicola,
    Digitale,
}

impl Tipo {
    /// Pausa fra due scatti oltre la quale comincia un blocco nuovo (SPEC §4.3), in minuti.
    pub fn pausa_minuti(self) -> i64 {
        match self {
            Tipo::Pellicola => 10,
            Tipo::Digitale => 180,
        }
    }

    /// Dove vanno i file del blocco e la cartella vuota accanto per le esportazioni (SPEC §5, N56).
    // shortcut: nomi in italiano; quando arriva il catalogo delle traduzioni si fissano nella lingua scelta con l'archivio (§5).
    fn sottocartelle(self) -> (&'static str, &'static str) {
        match self {
            Tipo::Pellicola => ("scansione", "conversione"),
            Tipo::Digitale => ("raw", "sviluppate"),
        }
    }
}

/// Un file della scheda. `data` è quella EXIF, «AAAA:MM:GG hh:mm:ss».
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Scatto {
    pub percorso: PathBuf,
    pub nome: String,
    pub modello: String,
    pub data: Option<String>,
    pub byte: u64,
}

impl Scatto {
    /// Riconosce lo stesso scatto su una scheda letta di nuovo (registro `importati`).
    pub fn chiave(&self) -> String {
        format!("{}|{}|{}|{}", self.modello, self.data.as_deref().unwrap_or(""), self.nome, self.byte)
    }
}

/// La scheda letta: gli scatti con data in ordine di scatto, e quelli senza data, che non hanno cartella (N35).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Scheda {
    pub scatti: Vec<Scatto>,
    pub senza_data: Vec<Scatto>,
}

/// Secondi da un'origine fissa per una data EXIF; None se non è una data vera (anche «0000:00:00 …»).
fn secondi(d: &str) -> Option<i64> {
    let n: Vec<i64> = d.split([':', ' ']).map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let [a, m, g, h, mi, s] = n[..] else { return None };
    if a < 1 || !(1..=12).contains(&m) || !(1..=31).contains(&g) {
        return None;
    }
    // giorni dal calendario civile (algoritmo di H. Hinnant)
    let a = if m <= 2 { a - 1 } else { a };
    let (era, mp) = (a.div_euclid(400), (m + 9) % 12);
    let anno_era = a - era * 400;
    let giorno_era = anno_era * 365 + anno_era / 4 - anno_era / 100 + (153 * mp + 2) / 5 + g - 1;
    Some((era * 146_097 + giorno_era) * 86_400 + h * 3600 + mi * 60 + s)
}

/// «2025:11:16 10:00:00» → «2025-11-16».
fn giorno(d: &str) -> String {
    d.get(..10).unwrap_or("").replace(':', "-")
}

pub(crate) fn estensione(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

pub(crate) fn e_raw(p: &Path) -> bool {
    RAW.contains(&estensione(p).as_str())
}

pub(crate) fn file_in(cartella: &Path, tutti: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(cartella)? {
        let e = e?;
        // nascosti saltati: «._» del Mac, .Trashes (le foto cancellate dalla fotocamera), .Spotlight
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let t = e.file_type()?;
        if t.is_dir() {
            file_in(&e.path(), tutti)?;
        } else if t.is_file() {
            tutti.push(e.path());
        }
    }
    Ok(())
}

/// Legge la scheda (o una cartella), sola lettura. Un video prende la data della foto che lo precede nella sua
/// cartella (stesso contatore della fotocamera), così si copia col suo blocco (N42).
// shortcut: la data EXIF si legge da JPG, TIFF e dai RAW in formato TIFF (NEF, DNG, ARW…); CR3 e HEIC finiscono senza data. Aggiungere un lettore quando una scheda vera li porta.
pub fn leggi_scheda(cartella: &Path) -> std::io::Result<Scheda> {
    let mut tutti = vec![];
    file_in(cartella, &mut tutti)?;
    tutti.sort();
    let mut s = Scheda::default();
    let (mut ultima, mut cartella_ultima): (Option<String>, Option<PathBuf>) = (None, None);
    for p in tutti {
        let est = estensione(&p);
        let video = VIDEO.contains(&est.as_str());
        if !video && !RAW.contains(&est.as_str()) && !FOTO.contains(&est.as_str()) {
            continue;
        }
        if cartella_ultima.as_deref() != p.parent() {
            (ultima, cartella_ultima) = (None, p.parent().map(Path::to_path_buf));
        }
        let (data, modello) = if video { (ultima.clone(), String::new()) } else { crate::exif_data::data_e_modello(&p) };
        let data = data.filter(|d| secondi(d).is_some());
        if !video && data.is_some() {
            ultima = data.clone();
        }
        let scatto = Scatto {
            nome: p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            byte: std::fs::metadata(&p)?.len(),
            percorso: p,
            modello,
            data,
        };
        if scatto.data.is_some() { s.scatti.push(scatto) } else { s.senza_data.push(scatto) }
    }
    s.scatti.sort_by(|a, b| (&a.data, &a.nome).cmp(&(&b.data, &b.nome)));
    Ok(s)
}

/// Indici degli scatti che aprono un blocco nuovo (il primo escluso): pausa oltre la soglia o giorno nuovo (SPEC §4.3).
// shortcut: manca il taglio allo scatto vuoto (fonte luminosa fra due rullini): la soglia è da provare su una scheda vera (SPEC §4.3).
pub fn proponi_tagli(scatti: &[Scatto], tipo: Tipo) -> Vec<usize> {
    let d = |i: usize| scatti[i].data.as_deref().unwrap_or("");
    (1..scatti.len())
        .filter(|&i| {
            giorno(d(i)) != giorno(d(i - 1))
                || secondi(d(i)).zip(secondi(d(i - 1))).map_or(true, |(b, a)| b - a > tipo.pausa_minuti() * 60)
        })
        .collect()
}

/// I blocchi come intervalli di indici, dati i tagli.
pub fn blocchi(n: usize, tagli: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut punti: Vec<usize> = tagli.iter().copied().filter(|&t| t > 0 && t < n).collect();
    punti.sort_unstable();
    punti.dedup();
    let inizi: Vec<usize> = std::iter::once(0).chain(punti).collect();
    inizi.iter().enumerate().filter(|_| n > 0).map(|(i, &a)| a..inizi.get(i + 1).copied().unwrap_or(n)).collect()
}

/// I dati che l'utente dà a un blocco (SPEC §4.4). Con `di_altri` il nome è quello del proprietario.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Dettagli {
    pub nome: String,
    pub di_altri: bool,
    pub lavoro: bool,
    pub cliente: String,
    pub pellicola: String,
    pub iso: String,
    pub sviluppo: String,
    pub diluizione: String,
}

impl Dettagli {
    /// I dati del rullino come rami del sidecar (D145); quelli lasciati vuoti non ci sono.
    // shortcut: nomi dei rami in italiano; con il catalogo delle traduzioni seguono la lingua (D96).
    fn rami(&self) -> Vec<String> {
        let sviluppo = format!("{} {}", self.sviluppo, self.diluizione);
        [("Pellicola", self.pellicola.as_str()), ("ISO", &self.iso), ("Sviluppo", sviluppo.trim())]
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(ramo, v)| format!("{ramo}|{v}"))
            .collect()
    }
}

/// Un nome scritto dall'utente che diventa parte di una cartella: niente separatori, niente nomi nascosti.
pub fn nome_valido(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.starts_with('.') || s.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return Err(format!("«{s}» non può diventare il nome di una cartella: togli i segni / \\ : * ? \" < > | e il punto iniziale"));
    }
    if s.chars().count() > 100 {
        return Err("Il nome è troppo lungo: al massimo 100 caratteri".into());
    }
    Ok(s.to_string())
}

/// Un blocco pronto da copiare o già copiato.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Blocco {
    pub tipo: Tipo,
    pub dettagli: Dettagli,
    pub scatti: Vec<Scatto>,
    /// Relativa all'archivio, o alla cartella Foto di altri se `dettagli.di_altri`.
    pub cartella: PathBuf,
    pub sicurezza_completa: bool,
}

impl Blocco {
    fn dove(&self) -> PathBuf {
        if self.dettagli.di_altri { self.cartella.clone() } else { self.cartella.join(self.tipo.sottocartelle().0) }
    }

    /// Scrive i dati del rullino nel sidecar accanto a una scansione copiata (D145). `Some`: il motivo per cui non si è scritto.
    fn scrivi_dati(&self, foto: &Path) -> std::io::Result<Option<&'static str>> {
        // la finestra propone gli ultimi valori usati anche per le foto digitali: lì non valgono
        let rami = if self.tipo == Tipo::Pellicola { self.dettagli.rami() } else { vec![] };
        if rami.is_empty() || VIDEO.contains(&estensione(foto).as_str()) {
            return Ok(None);
        }
        crate::sidecar::scrivi_rami(foto, &rami)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Importato {
    pub cartella: PathBuf,
    pub sha256: String,
}

/// Ciò che Importa ricorda fra un'apertura e l'altra (SPEC §7: `importati`, `blocchi`, `copie`).
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Registro {
    pub importati: BTreeMap<String, Importato>,
    /// Scatti lasciati fuori con «Non importare» (D104), per chiave.
    pub esclusi: BTreeSet<String>,
    pub blocchi: Vec<Blocco>,
    /// L'importazione cominciata e non finita: riprende da qui (D93, criterio 9).
    pub in_corso: Vec<Blocco>,
    /// `Esito::senza_dati` dei blocchi già finiti: se la copia si interrompe, l'avviso esce alla ripresa.
    #[serde(default)]
    pub senza_dati: BTreeMap<String, usize>,
}

/// Dove vanno le copie. `sicurezza` None: si salta e resta da completare. `altri`: la cartella Foto di altri.
pub struct Destinazioni<'a> {
    pub archivio: &'a Path,
    pub sicurezza: Option<&'a Path>,
    pub altri: Option<&'a Path>,
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Esito {
    pub copiati: usize,
    pub gia_presenti: usize,
    pub cartelle: Vec<PathBuf>,
    /// Foto copiate ma senza i dati del rullino accanto, per motivo (si legge dopo «le foto…»).
    pub senza_dati: BTreeMap<String, usize>,
}

pub fn sha256(f: &Path) -> std::io::Result<String> {
    let (mut h, mut buf, mut r) = (Sha256::new(), vec![0u8; 1 << 20], std::fs::File::open(f)?);
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        h.update(&buf[..n]);
    }
}

/// Copia `da` in `a` passando da un «.part», rilegge la copia e la confronta con `sha`, poi la rinomina.
/// Se `a` c'è già: stesso sha256 → saltata (true); diverso → errore, il file non si tocca.
fn copia_verificata(da: &Path, a: &Path, sha: &str) -> Result<bool, String> {
    let e = |x: std::io::Error| format!("{}: {x}", a.display());
    if a.exists() {
        return if sha256(a).map_err(e)? == sha {
            Ok(true)
        } else {
            Err(format!("C'è già un file diverso con questo nome, non lo tocco: {}", a.display()))
        };
    }
    std::fs::create_dir_all(a.parent().unwrap()).map_err(e)?;
    let parte = PathBuf::from(format!("{}.part", a.display()));
    let r = (|| {
        std::fs::copy(da, &parte).map_err(|x| format!("{}: {x}", da.display()))?;
        std::fs::OpenOptions::new().write(true).open(&parte).and_then(|f| f.sync_all()).map_err(e)?;
        if sha256(&parte).map_err(e)? != sha {
            return Err(format!("La copia di {} è diversa dall'originale", da.display()));
        }
        std::fs::rename(&parte, a).map_err(e)
    })();
    if r.is_err() {
        std::fs::remove_file(&parte).ok(); // l'unico file che l'app toglie: un suo «.part» non riuscito
    }
    r.map(|_| false)
}

/// Il file sulla scheda è ancora lo scatto letto all'inizio: dopo una scheda tolta, al suo posto può esserci un'altra
/// scheda della stessa fotocamera, con lo stesso nome e gli stessi DSC_xxxx.
fn stesso_scatto(s: &Scatto) -> std::io::Result<()> {
    let video = VIDEO.contains(&estensione(&s.percorso).as_str());
    let uguale = std::fs::metadata(&s.percorso)?.len() == s.byte
        && (video || crate::exif_data::data_e_modello(&s.percorso) == (s.data.clone(), s.modello.clone()));
    if uguale { Ok(()) } else { Err(std::io::Error::other("al posto della scheda di prima ce n'è un'altra")) }
}

impl Registro {
    pub fn leggi(file: &Path) -> Result<Self, String> {
        crate::leggi_json(file)
    }

    pub fn salva(&self, file: &Path) -> Result<(), String> {
        crate::salva_json(self, file)
    }

    /// Prepara l'importazione: un blocco per ogni intervallo fra i tagli, coi suoi dettagli. Lascia fuori gli scatti
    /// già importati e quelli in `esclusi`; ricorda gli esclusi e dimentica quelli rimessi dentro («Importa lo stesso»).
    /// Si ferma prima di copiare se a un lavoro manca il cliente, se manca la cartella Foto di altri,
    /// o se due file dello stesso blocco hanno lo stesso nome (SPEC §4.5).
    pub fn prepara(&mut self, tipo: Tipo, scatti: &[Scatto], tagli: &[usize], dettagli: &[Dettagli], esclusi: &BTreeSet<String>, dest: &Destinazioni) -> Result<(), String> {
        if !self.in_corso.is_empty() {
            return Err("C'è un'importazione a metà: riprendila o chiudila senza riprendere".into());
        }
        let intervalli = blocchi(scatti.len(), tagli);
        if dettagli.len() != intervalli.len() {
            return Err(format!("{} blocchi e {} dettagli", intervalli.len(), dettagli.len()));
        }
        let mut nuovi = vec![];
        let mut usate: BTreeSet<(bool, String)> = BTreeSet::new();
        for (n, (r, d)) in intervalli.into_iter().zip(dettagli).enumerate() {
            let mut d = d.clone();
            for campo in [&mut d.nome, &mut d.cliente] {
                *campo = nome_valido(campo)?;
            }
            for campo in [&mut d.pellicola, &mut d.iso, &mut d.sviluppo, &mut d.diluizione] {
                *campo = campo.trim().to_string();
                if tipo == Tipo::Pellicola && campo.contains(|c: char| c == '|' || c.is_control()) {
                    return Err(format!("Nel blocco {} «{campo}» ha un segno che non si può scrivere nei dati del rullino: togli | e le tabulazioni", n + 1));
                }
            }
            if d.lavoro && d.cliente.is_empty() && !d.di_altri {
                return Err(format!("Al blocco {} manca il cliente", n + 1));
            }
            let radice = if d.di_altri { dest.altri.ok_or("Scegli la cartella delle foto di altri")? } else { dest.archivio };
            let primo = scatti[r.start].data.as_deref().map(giorno).unwrap_or_default();
            let da_copiare: Vec<Scatto> = scatti[r].iter().filter(|s| !esclusi.contains(&s.chiave()) && !self.importati.contains_key(&s.chiave())).cloned().collect();
            let mut nomi = BTreeSet::new();
            if let Some(s) = da_copiare.iter().find(|s| !nomi.insert(s.nome.to_lowercase())) {
                return Err(format!("Nel blocco {} ci sono due file di nome {}: dividili in due blocchi", n + 1, s.nome));
            }
            if da_copiare.is_empty() {
                continue;
            }
            let anno = primo.get(..4).unwrap_or("").to_string();
            let titolo = match (d.lavoro && !d.di_altri, d.nome.is_empty()) {
                (true, true) => format!("{primo} {}", d.cliente),
                (true, false) => format!("{primo} {} - {}", d.cliente, d.nome),
                (false, true) => primo.clone(),
                (false, false) => format!("{primo} {}", d.nome),
            };
            // modello Generico (SPEC §5, D130): {Personale|Lavoro}/{Pellicola|Digitale}/{anno}/{mese}/
            let base = if d.di_altri {
                PathBuf::new()
            } else {
                let tipo_cartella = match tipo { Tipo::Pellicola => "Pellicola", Tipo::Digitale => "Digitale" };
                [if d.lavoro { "Lavoro" } else { "Personale" }, tipo_cartella, &anno, primo.get(5..7).unwrap_or("")].iter().collect()
            };
            let mut cartella = base.join(&titolo);
            for k in 2.. {
                // in minuscolo: sul Mac «Casentino» e «casentino» sono la stessa cartella
                if !radice.join(&cartella).exists() && !usate.contains(&(d.di_altri, cartella.to_string_lossy().to_lowercase())) {
                    break;
                }
                cartella = base.join(format!("{titolo} ({k})"));
            }
            usate.insert((d.di_altri, cartella.to_string_lossy().to_lowercase()));
            nuovi.push(Blocco { tipo, dettagli: d, scatti: da_copiare, cartella, sicurezza_completa: false });
        }
        for s in scatti {
            if esclusi.contains(&s.chiave()) { self.esclusi.insert(s.chiave()) } else { self.esclusi.remove(&s.chiave()) };
        }
        self.in_corso = nuovi;
        self.senza_dati.clear();
        Ok(())
    }

    /// File e byte dell'importazione preparata (riepilogo prima della copia, N36).
    pub fn riepilogo(&self) -> (usize, u64) {
        self.in_corso.iter().flat_map(|b| &b.scatti).fold((0, 0), |(n, b), s| (n + 1, b + s.byte))
    }

    /// Copia i blocchi preparati. Ogni file della scheda si legge una volta per il suo sha256, poi ogni copia si rilegge
    /// e si confronta. Il registro si salva dopo ogni blocco e prima di ogni errore: una scheda tolta a metà ferma la copia,
    /// e la volta dopo riprende saltando i file già copiati e verificati (criterio 9).
    pub fn copia(&mut self, dest: &Destinazioni, file_registro: &Path, mut avanzamento: impl FnMut(usize, usize)) -> Result<Esito, String> {
        let (totale, mut fatti, mut esito) = (self.riepilogo().0, 0, Esito::default());
        while let Some(b) = self.in_corso.first().cloned() {
            let radice = if b.dettagli.di_altri { dest.altri.ok_or("Scegli la cartella delle foto di altri")? } else { dest.archivio };
            let sicurezza = dest.sicurezza.filter(|_| !b.dettagli.di_altri);
            let mut motivi = vec![];
            let r = (|| {
                for r in std::iter::once(radice).chain(sicurezza) {
                    std::fs::create_dir_all(r.join(&b.dove())).map_err(|x| format!("{}: {x}", r.display()))?;
                    if !b.dettagli.di_altri {
                        std::fs::create_dir_all(r.join(&b.cartella).join(b.tipo.sottocartelle().1)).map_err(|x| x.to_string())?;
                    }
                }
                for s in &b.scatti {
                    let non_risponde = |x: std::io::Error| format!("La scheda non risponde ({}): ricollegala e riprendi. {x}", s.nome);
                    stesso_scatto(s).map_err(non_risponde)?;
                    let sha = sha256(&s.percorso).map_err(non_risponde)?;
                    let mut senza_dati = None;
                    for r in std::iter::once(radice).chain(sicurezza) {
                        let a = r.join(b.dove()).join(&s.nome);
                        if copia_verificata(&s.percorso, &a, &sha)? { esito.gia_presenti += 1 } else { esito.copiati += 1 }
                        // la foto è al sicuro: un sidecar che non riesce si dice alla fine, non ferma la copia
                        let motivo = b.scrivi_dati(&a).unwrap_or(Some("hanno dato un errore in scrittura"));
                        senza_dati = senza_dati.or(motivo);
                    }
                    motivi.extend(senza_dati);
                    self.importati.insert(s.chiave(), Importato { cartella: b.cartella.clone(), sha256: sha });
                    fatti += 1;
                    avanzamento(fatti, totale);
                }
                Ok::<_, String>(())
            })();
            if let Err(x) = r {
                self.salva(file_registro)?;
                return Err(x);
            }
            for m in motivi {
                *self.senza_dati.entry(m.into()).or_default() += 1;
            }
            let mut b = self.in_corso.remove(0);
            b.sicurezza_completa = b.dettagli.di_altri || sicurezza.is_some();
            esito.cartelle.push(radice.join(&b.cartella));
            self.blocchi.push(b);
            self.salva(file_registro)?;
        }
        esito.senza_dati = self.senza_dati.clone();
        Ok(esito)
    }

    /// «Chiudi senza riprendere» (N43): ciò che è già copiato resta registrato, e da completare nella copia di sicurezza.
    pub fn chiudi_senza_riprendere(&mut self) {
        for mut b in std::mem::take(&mut self.in_corso) {
            b.scatti.retain(|s| self.importati.contains_key(&s.chiave()));
            if !b.scatti.is_empty() {
                b.sicurezza_completa = b.dettagli.di_altri;
                self.blocchi.push(b);
            }
        }
    }

    /// Blocchi dell'archivio non ancora nella copia di sicurezza (la riga all'Inizio, SPEC §4.5).
    pub fn da_completare(&self) -> usize {
        self.blocchi.iter().filter(|b| !b.sicurezza_completa).count()
    }

    /// «Completa la copia»: dall'archivio alla copia di sicurezza, confrontando con gli sha256 presi dalla scheda.
    pub fn completa(&mut self, archivio: &Path, sicurezza: &Path, file_registro: &Path) -> Result<usize, String> {
        let (mut copiati, mut senza_dati) = (0, 0);
        for i in 0..self.blocchi.len() {
            let b = &self.blocchi[i];
            if b.sicurezza_completa {
                continue;
            }
            std::fs::create_dir_all(sicurezza.join(&b.cartella).join(b.tipo.sottocartelle().1)).map_err(|x| x.to_string())?;
            for s in &b.scatti {
                let sha = &self.importati.get(&s.chiave()).ok_or(format!("{} non è nel registro", s.nome))?.sha256;
                let (da, a) = (archivio.join(b.dove()).join(&s.nome), sicurezza.join(b.dove()).join(&s.nome));
                copiati += usize::from(!copia_verificata(&da, &a, sha)?);
                senza_dati += usize::from(b.scrivi_dati(&a).is_err()); // un sidecar che non riesce non ferma le foto
            }
            self.blocchi[i].sicurezza_completa = true;
            self.salva(file_registro)?;
        }
        if senza_dati > 0 {
            return Err(format!("Copia di sicurezza completa ({copiati} file copiati), ma senza i dati del rullino per {senza_dati} foto: errore in scrittura"));
        }
        Ok(copiati)
    }
}

#[cfg(test)]
pub(crate) mod test {
    use super::*;

    /// Un JPEG con la data EXIF (DateTime in IFD0).
    pub(crate) fn jpeg_con_data(data: &str) -> Vec<u8> {
        let mut jpg = std::io::Cursor::new(vec![]);
        image::RgbImage::new(4, 4).write_to(&mut jpg, image::ImageFormat::Jpeg).unwrap();
        let jpg = jpg.into_inner();
        let mut v = jpg[..2].to_vec();
        v.extend_from_slice(b"\xff\xe1\x00\x36Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x32\0\x02\0\0\0\x14\0\0\0\x1a\0\0\0\0");
        v.extend_from_slice(data.as_bytes());
        v.push(0);
        v.extend_from_slice(&jpg[2..]);
        v
    }

    fn scatto(nome: &str, data: &str) -> Scatto {
        Scatto { percorso: PathBuf::from(nome), nome: nome.into(), modello: "NIKON D750".into(), data: Some(data.into()), byte: 1 }
    }

    fn cartella_vuota(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("archivista-importa-{nome}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Ogni file della cartella (ricorsivo) col suo sha256, per vedere che la scheda non cambia.
    fn impronta_cartella(d: &Path) -> Vec<(PathBuf, String)> {
        let mut v = vec![];
        file_in(d, &mut v).unwrap();
        v.sort();
        v.into_iter().map(|p| (p.strip_prefix(d).unwrap().to_path_buf(), sha256(&p).unwrap())).collect()
    }

    #[test]
    fn date_exif_in_secondi() {
        assert_eq!(secondi("2025:11:16 10:00:00").unwrap() - secondi("2025:11:15 10:00:00").unwrap(), 86_400);
        assert_eq!(secondi("2024:03:01 00:00:00").unwrap() - secondi("2024:02:28 00:00:00").unwrap(), 2 * 86_400); // bisestile
        assert_eq!(secondi("0000:00:00 00:00:00"), None);
        assert_eq!(secondi("rotta"), None);
    }

    /// Criteri 2 e 3: tre sessioni dello stesso giorno separate da più di 3 ore; tre rullini da più di 10 minuti.
    #[test]
    fn tagli_proposti_per_pausa_e_per_giorno() {
        let dig = [
            scatto("a", "2025:11:16 08:00:00"), scatto("b", "2025:11:16 09:00:00"), // 1 ora: stessa sessione
            scatto("c", "2025:11:16 12:00:01"), // 3 ore e 1 secondo: taglio
            scatto("d", "2025:11:16 15:00:01"), // 3 ore esatte: niente taglio
            scatto("e", "2025:11:16 18:30:00"),
        ];
        assert_eq!(proponi_tagli(&dig, Tipo::Digitale), [2, 4]);
        assert_eq!(blocchi(dig.len(), &[2, 4]), [0..2, 2..4, 4..5]);
        let mut piu = vec![1, 2, 4]; // un clic fra due foto: 4 sessioni; un secondo clic: di nuovo 3
        assert_eq!(blocchi(dig.len(), &piu).len(), 4);
        piu.retain(|&t| t != 1);
        assert_eq!(blocchi(dig.len(), &piu).len(), 3);

        let pel = [scatto("1", "2025:11:16 10:00:00"), scatto("2", "2025:11:16 10:09:00"), scatto("3", "2025:11:16 10:20:00"), scatto("4", "2025:11:16 10:31:00")];
        assert_eq!(proponi_tagli(&pel, Tipo::Pellicola), [2, 3]);
        // cambio di giorno anche con una pausa breve
        let notte = [scatto("x", "2025:11:16 23:59:00"), scatto("y", "2025:11:17 00:01:00")];
        assert_eq!(proponi_tagli(&notte, Tipo::Digitale), [1]);
        assert!(blocchi(0, &[]).is_empty());
    }

    #[test]
    fn la_scheda_si_legge_senza_nascosti_e_i_video_seguono_la_foto() {
        let d = cartella_vuota("leggi");
        let dcim = d.join("DCIM/100NIKON");
        std::fs::create_dir_all(&dcim).unwrap();
        std::fs::create_dir_all(d.join(".Trashes")).unwrap();
        std::fs::write(dcim.join("DSC_0002.JPG"), jpeg_con_data("2025:11:16 11:00:00")).unwrap();
        std::fs::write(dcim.join("DSC_0001.JPG"), jpeg_con_data("2025:11:16 10:00:00")).unwrap();
        std::fs::write(dcim.join("DSC_0003.MOV"), b"video").unwrap();
        std::fs::write(dcim.join("._DSC_0001.JPG"), b"mac").unwrap();
        std::fs::write(d.join(".Trashes/DSC_0009.JPG"), jpeg_con_data("2025:11:16 12:00:00")).unwrap();
        std::fs::write(dcim.join("senza.jpg"), crate::miniature::test::jpeg_girato(1)).unwrap();
        std::fs::write(dcim.join("note.txt"), b"no").unwrap();
        let s = leggi_scheda(&d).unwrap();
        let nomi: Vec<_> = s.scatti.iter().map(|x| (x.nome.as_str(), x.data.as_deref().unwrap())).collect();
        assert_eq!(nomi, [("DSC_0001.JPG", "2025:11:16 10:00:00"), ("DSC_0002.JPG", "2025:11:16 11:00:00"), ("DSC_0003.MOV", "2025:11:16 11:00:00")]);
        assert_eq!(s.senza_data.iter().map(|x| x.nome.as_str()).collect::<Vec<_>>(), ["senza.jpg"]);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn nomi_che_non_possono_diventare_cartelle() {
        assert_eq!(nome_valido("  Casentino ").unwrap(), "Casentino");
        assert!(nome_valido("a/b").is_err() && nome_valido("..").is_err() && nome_valido("a:b").is_err());
        assert!(nome_valido(&"x".repeat(101)).is_err());
    }

    /// Criteri 4, 5 (cartella del rullino «Casentino»), 6, 7 e 8 su una scheda finta: copia verificata in due dischi, cartelle, nuova importazione
    /// senza doppioni, «Non importare» e «Importa lo stesso», copia di sicurezza completata dopo.
    #[test]
    fn copia_verificata_ripetibile_e_con_le_foto_lasciate_fuori() {
        let d = cartella_vuota("copia");
        let (scheda, arch, sic, reg) = (d.join("scheda"), d.join("archivio"), d.join("sicurezza"), d.join("registro.json"));
        std::fs::create_dir_all(&scheda).unwrap();
        for i in 0..5 {
            std::fs::write(scheda.join(format!("SCAN_{i}.TIF")), jpeg_con_data(&format!("2025:11:16 10:0{i}:00"))).unwrap();
        }
        let prima = impronta_cartella(&scheda);
        let s = leggi_scheda(&scheda).unwrap();
        let dettagli = [Dettagli { nome: "Casentino".into(), ..Default::default() }];
        let tagli = proponi_tagli(&s.scatti, Tipo::Pellicola);
        assert!(tagli.is_empty());

        // «Non importare» su 2 foto; la copia di sicurezza è staccata
        let fuori: BTreeSet<String> = s.scatti[1..3].iter().map(Scatto::chiave).collect();
        let solo_archivio = Destinazioni { archivio: &arch, sicurezza: None, altri: None };
        let mut r = Registro::default();
        r.prepara(Tipo::Pellicola, &s.scatti, &tagli, &dettagli, &fuori, &solo_archivio).unwrap();
        assert_eq!(r.riepilogo().0, 3);
        let e = r.copia(&solo_archivio, &reg, |_, _| {}).unwrap();
        assert_eq!((e.copiati, e.gia_presenti), (3, 0));
        let dove = arch.join("Personale/Pellicola/2025/11/2025-11-16 Casentino");
        assert!(dove.join("scansione/SCAN_0.TIF").exists() && dove.join("conversione").is_dir());
        assert!(!dove.join("scansione/SCAN_1.TIF").exists());
        assert_eq!(sha256(&dove.join("scansione/SCAN_4.TIF")).unwrap(), sha256(&scheda.join("SCAN_4.TIF")).unwrap());
        assert_eq!(r.da_completare(), 1);
        assert_eq!(impronta_cartella(&scheda), prima, "la scheda non cambia");

        // la stessa scheda di nuovo: le 2 restano fuori, le altre sono già importate; poi «Importa lo stesso» su una
        let mut r = Registro::leggi(&reg).unwrap();
        let tutte = Destinazioni { archivio: &arch, sicurezza: Some(&sic), altri: None };
        r.prepara(Tipo::Pellicola, &s.scatti, &tagli, &dettagli, &r.esclusi.clone(), &tutte).unwrap();
        assert!(r.in_corso.is_empty());
        let ancora_fuori: BTreeSet<String> = [s.scatti[2].chiave()].into();
        r.prepara(Tipo::Pellicola, &s.scatti, &tagli, &dettagli, &ancora_fuori, &tutte).unwrap();
        assert_eq!(r.in_corso[0].scatti.iter().map(|x| x.nome.as_str()).collect::<Vec<_>>(), ["SCAN_1.TIF"]);
        assert_eq!(r.in_corso[0].cartella, PathBuf::from("Personale/Pellicola/2025/11/2025-11-16 Casentino (2)"), "due blocchi non condividono una cartella");
        r.copia(&tutte, &reg, |_, _| {}).unwrap();
        assert_eq!(r.esclusi, ancora_fuori);

        // copia di sicurezza: il primo blocco era da completare
        assert_eq!(r.da_completare(), 1);
        assert_eq!(r.completa(&arch, &sic, &reg).unwrap(), 3);
        assert_eq!(r.da_completare(), 0);
        for n in ["SCAN_0.TIF", "SCAN_3.TIF", "SCAN_4.TIF"] {
            assert_eq!(sha256(&sic.join("Personale/Pellicola/2025/11/2025-11-16 Casentino/scansione").join(n)).unwrap(), sha256(&scheda.join(n)).unwrap());
        }
        assert!(sic.join("Personale/Pellicola/2025/11/2025-11-16 Casentino (2)/scansione/SCAN_1.TIF").exists());
        assert_eq!(impronta_cartella(&scheda), prima);
        std::fs::remove_dir_all(&d).ok();
    }
    /// D145: pellicola, ISO e sviluppo finiscono nel sidecar di ogni scansione, in tutte e due le copie; le foto restano identiche.
    #[test]
    fn i_dati_del_rullino_vanno_nei_sidecar() {
        use crate::sidecar::{leggi_lista, percorso, NS_DC, NS_LR};
        let d = cartella_vuota("rullino");
        let (scheda, arch, sic, reg) = (d.join("scheda"), d.join("archivio"), d.join("sicurezza"), d.join("registro.json"));
        std::fs::create_dir_all(&scheda).unwrap();
        // un RAW, un JPG, un JPG con l'autore dentro (il sidecar lo nasconderebbe) e un video
        std::fs::write(scheda.join("A_1.NEF"), &jpeg_con_data("2025:11:16 10:00:00")[12..]).unwrap();
        std::fs::write(scheda.join("A_2.JPG"), jpeg_con_data("2025:11:16 10:01:00")).unwrap();
        let mut con_autore = jpeg_con_data("2025:11:16 10:02:00");
        con_autore.splice(2..2, *b"\xff\xed\x00\x22Photoshop 3.0\08BIM\x04\x04\0\0\0\0\0\x06\x1c\x02\x50\0\x01A");
        std::fs::write(scheda.join("A_3.JPG"), con_autore).unwrap();
        std::fs::write(scheda.join("A_4.MOV"), b"video").unwrap();
        let prima = impronta_cartella(&scheda);
        let s = leggi_scheda(&scheda).unwrap();
        assert_eq!(s.scatti.len(), 4);
        let dati = Dettagli { pellicola: " HP5 ".into(), iso: "1600".into(), sviluppo: "Rodinal".into(), diluizione: "1+50".into(), ..Default::default() };
        let tutte = Destinazioni { archivio: &arch, sicurezza: Some(&sic), altri: None };
        let mut r = Registro::default();
        r.prepara(Tipo::Pellicola, &s.scatti, &[], &[dati.clone()], &BTreeSet::new(), &tutte).unwrap();
        let e = r.copia(&tutte, &reg, |_, _| {}).unwrap();
        assert_eq!((e.copiati, e.senza_dati.values().copied().collect::<Vec<_>>()), (8, vec![1]), "{:?}", e.senza_dati);
        let blocco = "Personale/Pellicola/2025/11/2025-11-16/scansione";
        for dove in [arch.join(blocco), sic.join(blocco)] {
            for n in ["A_1.NEF", "A_2.JPG"] {
                let t = std::fs::read_to_string(percorso(&dove.join(n))).unwrap();
                assert_eq!(leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), ["Pellicola|HP5", "ISO|1600", "Sviluppo|Rodinal 1+50"]);
                assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["HP5", "1600", "Rodinal 1+50"]);
            }
            let foto: Vec<_> = impronta_cartella(&dove).into_iter().filter(|(p, _)| estensione(p) != "xmp").collect();
            assert_eq!(foto, prima, "foto identiche");
            assert_eq!(std::fs::read_dir(&dove).unwrap().count(), 4 + 2, "due sidecar e nessun temporaneo");
        }
        assert_eq!(impronta_cartella(&scheda), prima, "la scheda non cambia");

        // copia ripresa e copia di sicurezza completata dopo: gli stessi sidecar, senza parole doppie
        let sidecar = arch.join(blocco).join("A_1.xmp");
        let testo = std::fs::read_to_string(&sidecar).unwrap();
        let mut b = r.blocchi.pop().unwrap();
        b.sicurezza_completa = false;
        r.in_corso.push(b);
        std::fs::remove_dir_all(&sic).unwrap();
        let solo_archivio = Destinazioni { sicurezza: None, ..tutte };
        assert_eq!(r.copia(&solo_archivio, &reg, |_, _| {}).unwrap().gia_presenti, 4);
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), testo);
        assert_eq!(r.completa(&arch, &sic, &reg).unwrap(), 4);
        assert_eq!(std::fs::read_to_string(sic.join(blocco).join("A_1.xmp")).unwrap(), testo);

        // un sidecar nostro ma troncato nella copia di sicurezza: le foto arrivano tutte, il blocco è completo e l'errore si dice
        std::fs::remove_file(sic.join(blocco).join("A_4.MOV")).unwrap();
        std::fs::write(sic.join(blocco).join("A_1.xmp"), "<x:xmpmeta x:xmptk=\"Archivista\"").unwrap();
        r.blocchi[0].sicurezza_completa = false;
        assert!(r.completa(&arch, &sic, &reg).unwrap_err().contains("per 1 foto"));
        assert!(sic.join(blocco).join("A_4.MOV").exists() && r.da_completare() == 0);

        // scheda tolta nel secondo blocco: l'avviso del primo arriva alla ripresa
        let arch2 = d.join("archivio2");
        let dest2 = Destinazioni { archivio: &arch2, sicurezza: None, altri: None };
        let (mut r2, tolta) = (Registro::default(), d.join("tolta"));
        r2.prepara(Tipo::Pellicola, &s.scatti, &[3], &[dati.clone(), dati.clone()], &BTreeSet::new(), &dest2).unwrap();
        r2.copia(&dest2, &reg, |n, _| if n == 3 { std::fs::rename(&scheda, &tolta).unwrap() }).unwrap_err();
        std::fs::rename(&tolta, &scheda).unwrap();
        let e = Registro::leggi(&reg).unwrap().copia(&dest2, &reg, |_, _| {}).unwrap();
        assert_eq!(e.senza_dati.values().sum::<usize>(), 1);

        // un DNG può avere dentro parole e stelle: nel dubbio si salta
        let dng = d.join("A_9.dng");
        std::fs::write(&dng, b"II*\0").unwrap();
        assert!(crate::sidecar::scrivi_rami(&dng, &["ISO|1600".into()]).unwrap().is_some() && !percorso(&dng).exists());

        // un sidecar di un altro programma non si tocca
        std::fs::write(&sidecar, "di un altro programma").unwrap();
        r.senza_dati.clear();
        r.in_corso.push(r.blocchi[0].clone());
        let e = r.copia(&solo_archivio, &reg, |_, _| {}).unwrap();
        assert_eq!(e.senza_dati.values().sum::<usize>(), 2);
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), "di un altro programma");

        // nelle foto digitali i valori proposti non si scrivono; un «|» spezzerebbe il ramo
        let mut r = Registro::default();
        r.prepara(Tipo::Digitale, &s.scatti, &[], &[dati], &BTreeSet::new(), &solo_archivio).unwrap();
        r.copia(&solo_archivio, &reg, |_, _| {}).unwrap();
        assert_eq!(std::fs::read_dir(arch.join("Personale/Digitale/2025/11/2025-11-16/raw")).unwrap().count(), 4);
        let storto = Dettagli { pellicola: "HP5|x".into(), ..Default::default() };
        assert!(Registro::default().prepara(Tipo::Pellicola, &s.scatti, &[], &[storto], &BTreeSet::new(), &solo_archivio).unwrap_err().contains("HP5|x"));
        std::fs::remove_dir_all(&d).ok();
    }

    /// Criterio 9: scheda tolta a metà. La copia si ferma, il registro ricorda il blocco; ricollegata, riprende senza doppioni.
    #[test]
    fn scheda_tolta_a_meta_e_ripresa() {
        let d = cartella_vuota("ripresa");
        let (scheda, arch, reg) = (d.join("scheda"), d.join("archivio"), d.join("registro.json"));
        std::fs::create_dir_all(&scheda).unwrap();
        for i in 0..3 {
            std::fs::write(scheda.join(format!("DSC_{i}.JPG")), jpeg_con_data(&format!("2025:11:16 10:0{i}:00"))).unwrap();
        }
        let s = leggi_scheda(&scheda).unwrap();
        let dest = Destinazioni { archivio: &arch, sicurezza: None, altri: None };
        let mut r = Registro::default();
        r.prepara(Tipo::Digitale, &s.scatti, &[], &[Dettagli::default()], &BTreeSet::new(), &dest).unwrap();
        let tolta = d.join("tolta");
        let err = r
            .copia(&dest, &reg, |n, _| if n == 2 { std::fs::rename(&scheda, &tolta).unwrap() })
            .unwrap_err();
        assert!(err.contains("La scheda non risponde"), "{err}");
        let mut r = Registro::leggi(&reg).unwrap();
        assert_eq!(r.in_corso.len(), 1);
        assert!(r.prepara(Tipo::Digitale, &s.scatti, &[], &[Dettagli::default()], &BTreeSet::new(), &dest).is_err(), "prima si riprende");
        // un'altra scheda della stessa fotocamera, con gli stessi nomi: non si copia
        std::fs::create_dir_all(&scheda).unwrap();
        for i in 0..3 {
            std::fs::write(scheda.join(format!("DSC_{i}.JPG")), jpeg_con_data(&format!("2026:01:02 10:0{i}:00"))).unwrap();
        }
        assert!(r.copia(&dest, &reg, |_, _| {}).unwrap_err().contains("un'altra"));
        std::fs::remove_dir_all(&scheda).unwrap();
        std::fs::rename(&tolta, &scheda).unwrap();
        let e = r.copia(&dest, &reg, |_, _| {}).unwrap();
        assert_eq!((e.copiati, e.gia_presenti), (1, 2));
        let sessione = arch.join("Personale/Digitale/2025/11/2025-11-16/raw");
        assert_eq!(std::fs::read_dir(&sessione).unwrap().count(), 3, "niente doppioni né «.part»");
        assert!(arch.join("Personale/Digitale/2025/11/2025-11-16/sviluppate").is_dir());
        std::fs::remove_dir_all(&d).ok();
    }

    /// «Chiudi senza riprendere»: i file già copiati restano nel registro e la copia di sicurezza resta da completare.
    #[test]
    fn chiudere_senza_riprendere_non_perde_la_copia_di_sicurezza() {
        let mut r = Registro::default();
        let (a, b) = (scatto("a", "2025:11:16 10:00:00"), scatto("b", "2025:11:16 10:01:00"));
        r.importati.insert(a.chiave(), Importato { cartella: "x".into(), sha256: "0".into() });
        r.in_corso.push(Blocco { tipo: Tipo::Digitale, dettagli: Dettagli::default(), scatti: vec![a.clone(), b], cartella: "x".into(), sicurezza_completa: false });
        r.chiudi_senza_riprendere();
        assert!(r.in_corso.is_empty());
        assert_eq!((r.blocchi[0].scatti.clone(), r.da_completare()), (vec![a], 1));
    }

    #[test]
    fn la_copia_si_ferma_prima_di_partire() {
        let arch = cartella_vuota("ferma");
        let dest = Destinazioni { archivio: &arch, sicurezza: None, altri: None };
        let due = [scatto("DSC_0001.JPG", "2025:11:16 10:00:00"), Scatto { percorso: "b/DSC_0001.JPG".into(), ..scatto("DSC_0001.JPG", "2025:11:16 10:01:00") }];
        let mut r = Registro::default();
        let e = r.prepara(Tipo::Digitale, &due, &[], &[Dettagli::default()], &BTreeSet::new(), &dest).unwrap_err();
        assert!(e.contains("due file di nome DSC_0001.JPG"), "{e}");
        let lavoro = Dettagli { lavoro: true, ..Default::default() };
        assert!(r.prepara(Tipo::Digitale, &due[..1], &[], &[lavoro], &BTreeSet::new(), &dest).unwrap_err().contains("manca il cliente"));
        let altri = Dettagli { di_altri: true, nome: "Anna".into(), ..Default::default() };
        assert!(r.prepara(Tipo::Digitale, &due[..1], &[], &[altri.clone()], &BTreeSet::new(), &dest).is_err());
        let fuori = arch.join("altri");
        let dest = Destinazioni { archivio: &arch, sicurezza: None, altri: Some(&fuori) };
        r.prepara(Tipo::Digitale, &due[..1], &[], &[altri], &BTreeSet::new(), &dest).unwrap();
        assert_eq!(r.in_corso[0].cartella, PathBuf::from("2025-11-16 Anna"));
        let cliente = Dettagli { lavoro: true, cliente: "Rossi".into(), nome: "Matrimonio".into(), ..Default::default() };
        r.in_corso.clear();
        r.prepara(Tipo::Digitale, &due[..1], &[], &[cliente], &BTreeSet::new(), &dest).unwrap();
        assert_eq!(r.in_corso[0].cartella, PathBuf::from("Lavoro/Digitale/2025/11/2025-11-16 Rossi - Matrimonio"));
        // stesso giorno, nomi che differiscono solo per le maiuscole: due cartelle distinte anche sul Mac
        r.in_corso.clear();
        let due_giri = [scatto("1.JPG", "2025:11:16 10:00:00"), scatto("2.JPG", "2025:11:16 20:00:00")];
        let nomi = [Dettagli { nome: "Casentino".into(), ..Default::default() }, Dettagli { nome: "casentino".into(), ..Default::default() }];
        r.prepara(Tipo::Digitale, &due_giri, &[1], &nomi, &BTreeSet::new(), &dest).unwrap();
        assert_eq!(r.in_corso[1].cartella, PathBuf::from("Personale/Digitale/2025/11/2025-11-16 casentino (2)"));
        std::fs::remove_dir_all(&arch).ok();
    }
}
