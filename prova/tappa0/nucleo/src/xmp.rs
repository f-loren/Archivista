//! Aggiornamento di un sidecar XMP campo per campo (SPEC §6, D99, D121, D145, D146, D151, D160).
//!
//! Metodo «taglia e cuci»: roxmltree dice dove stanno i campi (intervalli di byte, attributi compresi) e il risultato
//! si ottiene incollando pezzi del testo originale con i soli pezzi nuovi. Niente DOM da riscrivere: attributi,
//! rientri, xpacket e storia di darktable fuori dal campo toccato restano gli stessi byte.
//! Dopo ogni campo il testo si rianalizza e il campo si rilegge: se qualcosa non torna, errore e nessun file scritto.
use crate::sidecar::{nostro, percorso, valido, xml as scappa};
use roxmltree::{Document, Node};
use std::io::{self, Error, ErrorKind, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

pub const NS_DC: &str = "http://purl.org/dc/elements/1.1/";
pub const NS_LR: &str = "http://ns.adobe.com/lightroom/1.0/";
pub const NS_XMP: &str = "http://ns.adobe.com/xap/1.0/";
/// Spazio dei nomi dei campi propri di Archivista (`archivista:rifiutate`, la nota, la tavola…), prefisso preferito `archivista`.
/// PROPOSTA, DA CONFERMARE PRIMA DI SCRIVERE IN ARCHIVI VERI: finisce nei file dell'utente e poi non si cambia più.
pub const NS_ARCHIVISTA: &str = "https://archivista.app/ns/1.0/";
const NS_RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const NS_XML: &str = "http://www.w3.org/XML/1998/namespace";

/// Un sidecar nuovo parte da qui (come `vuoto` di FotoTag), riconoscibile come nostro da `x:xmptk="Archivista"`.
const VUOTO: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Archivista\">\n \
<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
<rdf:Description rdf:about=\"\"/>\n \
</rdf:RDF>\n\
</x:xmpmeta>\n";

#[derive(Debug, Clone, PartialEq)]
pub enum Valore {
    Bag(Vec<String>),
    Seq(Vec<String>),
    /// Testi alternativi: (lingua, testo), la lingua va in `xml:lang` (`x-default`, `it-IT`…). Si legge con `leggi_alt`.
    Alt(Vec<(String, String)>),
    /// Proprietà semplice. Il testo vuoto, o di soli spazi e a capo (che alla rilettura non si distingue dal vuoto),
    /// vale «togli il campo», come la lista vuota.
    Testo(String),
}

impl Valore {
    fn voci(&self) -> Vec<String> {
        match self {
            Valore::Bag(l) | Valore::Seq(l) => l.clone(),
            Valore::Alt(l) => l.iter().map(|(_, t)| t.clone()).collect(),
            Valore::Testo(t) if t.trim().is_empty() => vec![],
            Valore::Testo(t) => vec![t.clone()],
        }
    }
}

/// Un campo da scrivere: `valore: None` (o una lista vuota) vuol dire «togli il campo».
#[derive(Debug, Clone)]
pub struct Campo<'a> {
    pub ns: &'a str,
    /// Prefisso preferito: si usa solo se il namespace non è già dichiarato nel documento.
    pub prefisso: &'a str,
    pub nome: &'a str,
    pub valore: Option<Valore>,
}

/// Porta di `Scrittura.unisci` di FotoTag: restano le voci presenti che non sono né «già scritte da Archivista» né
/// nelle nuove (cioè quelle di altri programmi), poi si aggiungono le nuove senza doppioni.
/// Le voci si confrontano in forma NFC: «città» scritta con l'accento scomposto (da un altro programma o da un'altra
/// tastiera) è la stessa parola. Delle voci uguali si tiene la prima; le nuove vengono dopo e vincono sulle esistenti.
pub fn unisci(esistenti: &[String], gia_scritte: &[String], nuove: &[String]) -> Vec<String> {
    let (gia, nu): (Vec<String>, Vec<String>) = (gia_scritte.iter().map(|s| nfc(s)).collect(), nuove.iter().map(|s| nfc(s)).collect());
    let mut v: Vec<String> = vec![];
    let mut chiavi: Vec<String> = vec![];
    let da_tenere = esistenti.iter().filter(|e| !gia.contains(&nfc(e)) && !nu.contains(&nfc(e)));
    for e in da_tenere.chain(nuove) {
        let k = nfc(e);
        if !chiavi.contains(&k) {
            chiavi.push(k);
            v.push(e.clone());
        }
    }
    v
}

pub(crate) fn nfc(s: &str) -> String {
    use tokenizers::{normalizers::NFC, NormalizedString, Normalizer};
    let mut n = NormalizedString::from(s);
    NFC.normalize(&mut n).ok(); // NFC non fallisce: se mai, resta la stringa com'è
    n.get().to_string()
}

// ---- lettura ----

fn analizza(xmp: &str) -> Result<Document<'_>, String> {
    Document::parse(xmp).map_err(|e| format!("il sidecar non si legge come XML: {e}"))
}

fn e_rdf(n: &Node, nome: &str) -> bool {
    n.is_element() && n.tag_name().namespace() == Some(NS_RDF) && n.tag_name().name() == nome
}

/// Gli rdf:Description di primo livello (exiftool ne scrive uno per namespace), in ordine di documento.
fn descrizioni<'a, 'i>(doc: &'a Document<'i>) -> Result<Vec<Node<'a, 'i>>, String> {
    let d: Vec<_> = doc.descendants().filter(|n| e_rdf(n, "Description") && n.parent().is_some_and(|p| e_rdf(&p, "RDF"))).collect();
    if d.is_empty() { Err("sidecar senza rdf:Description".into()) } else { Ok(d) }
}

fn testo_di(n: Node) -> String {
    n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()
}

/// Voci di un elemento: i `li` del contenitore (Bag, Seq, Alt) oppure il testo semplice.
/// Ogni voce è (lingua, testo): la lingua è `xml:lang` del `li` (`x-default` se manca), vuota per un testo semplice.
fn voci_elemento(e: Node, esatto: bool) -> Vec<(String, String)> {
    if let Some(c) = e.children().find(|c| ["Bag", "Seq", "Alt"].iter().any(|n| e_rdf(c, n))) {
        return c.children().filter(|l| e_rdf(l, "li")).map(|l| (l.attribute((NS_XML, "lang")).unwrap_or("x-default").to_string(), testo_di(l))).collect();
    }
    let t = testo_di(e);
    if t.trim().is_empty() { vec![] } else { vec![(String::new(), if esatto { t } else { t.trim().to_string() })] }
}

enum Dove {
    /// `dichiarazioni`: gli xmlns scritti sull'elemento stesso, da rimettere quando lo si riscrive.
    Elemento { desc: usize, r: Range<usize>, dichiarazioni: String },
    Attributo { desc: usize, r: Range<usize>, valore: Range<usize> },
}

/// I namespace che l'elemento dichiara da sé (non li ha già il padre), come attributi `xmlns` da rimettere nel tag.
fn dichiarazioni_proprie(e: &Node, padre: &Node) -> String {
    e.namespaces()
        .filter(|n| !padre.namespaces().any(|x| x.name() == n.name() && x.uri() == n.uri()))
        .map(|n| match n.name() {
            Some(p) => format!(" xmlns:{p}=\"{}\"", scappa_attributo(n.uri())),
            None => format!(" xmlns=\"{}\"", scappa_attributo(n.uri())),
        })
        .collect()
}

/// Dove sta il campo (in qualunque Description, come attributo o come elemento) e che valori ha, in ordine.
fn cerca(descs: &[Node], ns: &str, nome: &str, esatto: bool) -> (Vec<Dove>, Vec<(String, String)>) {
    let (mut dove, mut valori) = (vec![], vec![]);
    for (i, d) in descs.iter().enumerate() {
        for a in d.attributes().filter(|a| a.namespace() == Some(ns) && a.name() == nome) {
            dove.push(Dove::Attributo { desc: i, r: a.range(), valore: a.range_value() });
            valori.push((String::new(), a.value().to_string()));
        }
        for e in d.children().filter(|e| e.is_element() && e.tag_name().namespace() == Some(ns) && e.tag_name().name() == nome) {
            dove.push(Dove::Elemento { desc: i, r: e.range(), dichiarazioni: dichiarazioni_proprie(&e, d) });
            valori.extend(voci_elemento(e, esatto));
        }
    }
    (dove, valori)
}

/// Le voci di un campo lista (Bag, Seq, Alt), di un testo semplice senza contenitore o di un attributo,
/// in tutti gli rdf:Description. Il testo semplice si legge senza spazi attorno, come FotoTag.
pub fn leggi_lista(xmp: &str, ns: &str, nome: &str) -> Result<Vec<String>, String> {
    let doc = analizza(xmp)?;
    let descs = descrizioni(&doc)?;
    let del_campo = |e: &Node| e.is_element() && e.tag_name().namespace() == Some(ns) && e.tag_name().name() == nome;
    let semplice = |e: Node| {
        let mut figli = e.children().filter(|c| c.is_element());
        figli.all(|c| ["Bag", "Seq", "Alt"].iter().any(|n| e_rdf(&c, n)) && c.children().filter(|l| l.is_element()).all(|l| {
            e_rdf(&l, "li") && !l.children().any(|x| x.is_element()) && l.attributes().all(|a| a.namespace() == Some(NS_XML))
        }))
    };
    if !descs.iter().flat_map(|d| d.children()).filter(del_campo).all(semplice) {
        // letta come testo sarebbe vuota, e riscrivere il campo la perderebbe
        return Err(format!("{nome}: ha voci che non sono semplici parole"));
    }
    Ok(cerca(&descs, ns, nome, false).1.into_iter().map(|(_, t)| t).collect())
}

/// Come `leggi_lista` ma con la lingua di ogni voce (`xml:lang`, `x-default` se manca): per un campo Alt.
pub fn leggi_alt(xmp: &str, ns: &str, nome: &str) -> Result<Vec<(String, String)>, String> {
    let doc = analizza(xmp)?;
    Ok(cerca(&descrizioni(&doc)?, ns, nome, false).1)
}

/// Il valore di un campo semplice (attributo o elemento di solo testo), com'è scritto; `None` se manca.
pub fn leggi_testo(xmp: &str, ns: &str, nome: &str) -> Result<Option<String>, String> {
    let doc = analizza(xmp)?;
    Ok(cerca(&descrizioni(&doc)?, ns, nome, true).1.into_iter().next().map(|(_, t)| t))
}

// ---- modifica ----

fn controlla(c: &Campo) -> Result<(), String> {
    let nome_ok = |s: &str| {
        s.chars().next().is_some_and(|x| x.is_ascii_alphabetic() || x == '_')
            && s.chars().all(|x| x.is_ascii_alphanumeric() || matches!(x, '_' | '-' | '.'))
    };
    if !nome_ok(c.nome) {
        return Err(format!("nome di campo non valido: {:?}", c.nome));
    }
    if !nome_ok(c.prefisso) {
        return Err(format!("prefisso non valido: {:?}", c.prefisso));
    }
    if c.ns.is_empty() || c.ns.contains(['"', '\'', '<', '&']) || !valido(c.ns) {
        return Err(format!("namespace non valido: {:?}", c.ns));
    }
    if let Some(Valore::Alt(l)) = &c.valore {
        if let Some((g, _)) = l.iter().find(|(g, _)| g.is_empty() || !g.chars().all(|x| x.is_ascii_alphanumeric() || x == '-')) {
            return Err(format!("lingua non valida: {g:?}"));
        }
    }
    match c.valore.iter().flat_map(Valore::voci).find(|v| !valido(v)) {
        Some(v) => Err(format!("valore con caratteri non ammessi in XML: {v:?}")),
        None => Ok(()),
    }
}

fn scappa_attributo(s: &str) -> String {
    scappa(s).replace('\'', "&apos;").replace('\n', "&#10;").replace('\t', "&#9;")
}

/// Fine riga del documento: `\r\n` se la prima riga ne ha uno, altrimenti `\n`.
fn a_capo(xmp: &str) -> &'static str {
    if xmp.find('\n').is_some_and(|i| i > 0 && xmp.as_bytes()[i - 1] == b'\r') { "\r\n" } else { "\n" }
}

/// Spazi e tab all'inizio della riga che contiene `pos`.
fn rientro_riga(xmp: &str, pos: usize) -> &str {
    let r = &xmp[xmp[..pos].rfind('\n').map_or(0, |i| i + 1)..];
    &r[..r.len() - r.trim_start_matches([' ', '\t']).len()]
}

/// Prima di `pos` su quella riga ci sono solo spazi.
fn inizia_riga(xmp: &str, pos: usize) -> bool {
    xmp[xmp[..pos].rfind('\n').map_or(0, |i| i + 1)..pos].chars().all(|c| c == ' ' || c == '\t')
}

/// Di quanto rientrano i figli di una Description: lo dicono i figli stessi, poi il padre, poi un solo spazio (un tab se il file usa tab).
fn passo_di(xmp: &str, d: &Node) -> String {
    let ind_d = rientro_riga(xmp, d.range().start);
    for c in d.children().filter(|c| c.is_element() && inizia_riga(xmp, c.range().start)) {
        let i = rientro_riga(xmp, c.range().start);
        if i.len() > ind_d.len() && i.starts_with(ind_d) {
            return i[ind_d.len()..].to_string();
        }
    }
    if let Some(p) = d.parent().filter(|p| p.is_element()) {
        let ip = rientro_riga(xmp, p.range().start);
        if ind_d.len() > ip.len() && ind_d.starts_with(ip) {
            return ind_d[ip.len()..].to_string();
        }
    }
    (if ind_d.contains('\t') { "\t" } else { " " }).to_string()
}

/// Nome con prefisso così com'è scritto nel tag aperto di `<nome ...`.
fn nome_tag(sorgente: &str) -> &str {
    let s = &sorgente[1..];
    &s[..s.find(|c: char| c.is_whitespace() || c == '/' || c == '>').unwrap_or(s.len())]
}

fn con_prefisso(p: &str, nome: &str) -> String {
    if p.is_empty() { nome.to_string() } else { format!("{p}:{nome}") }
}

/// Il prefisso di rdf visibile in una Description ("" se è lo spazio dei nomi predefinito).
fn prefisso_rdf<'a>(d: &Node<'a, '_>) -> &'a str {
    d.namespaces().find(|n| n.uri() == NS_RDF).and_then(|n| n.name()).unwrap_or("")
}

/// Il campo come elemento, rientrato come i fratelli (`ind` = rientro della sua riga).
fn serializza(q: &str, dichiarazioni: &str, rdf: &str, v: &Valore, ind: &str, passo: &str, nl: &str) -> String {
    let (cont, voci) = match v {
        Valore::Testo(t) => return format!("<{q}{dichiarazioni}>{}</{q}>", scappa(t)),
        Valore::Bag(l) => ("Bag", l.iter().map(|t| (None, t)).collect::<Vec<_>>()),
        Valore::Seq(l) => ("Seq", l.iter().map(|t| (None, t)).collect()),
        Valore::Alt(l) => ("Alt", l.iter().map(|(g, t)| (Some(g), t)).collect()),
    };
    let (cont, li) = (con_prefisso(rdf, cont), con_prefisso(rdf, "li"));
    let mut s = format!("<{q}{dichiarazioni}>{nl}{ind}{passo}<{cont}>");
    for (lingua, x) in voci {
        let lang = lingua.map(|g| format!(" xml:lang=\"{}\"", scappa_attributo(g))).unwrap_or_default();
        s += &format!("{nl}{ind}{passo}{passo}<{li}{lang}>{}</{li}>", scappa(x));
    }
    s + &format!("{nl}{ind}{passo}</{cont}>{nl}{ind}</{q}>")
}

/// Cosa tagliare per togliere un campo: l'elemento con la sua riga (se sta da solo), l'attributo con lo spazio prima.
fn togli(xmp: &str, d: &Dove) -> Range<usize> {
    match d {
        Dove::Attributo { r, .. } => xmp[..r.start].trim_end().len()..r.end,
        Dove::Elemento { r, .. } => {
            if !inizia_riga(xmp, r.start) {
                return r.clone();
            }
            let resto = &xmp[r.end..];
            let fine = resto.find('\n');
            if resto[..fine.unwrap_or(resto.len())].chars().all(|c| matches!(c, ' ' | '\t' | '\r')) {
                let ini = xmp[..r.start].rfind('\n').map_or(0, |i| i + 1);
                ini..r.end + fine.map_or(resto.len(), |f| f + 1)
            } else {
                r.clone()
            }
        }
    }
}

/// Il prefisso per un campo nuovo: quello già dichiarato per il suo namespace, altrimenti il preferito (o `preferito2`…
/// se un altro namespace lo usa già da qualche parte), da dichiarare sul tag della Description.
fn prefisso_campo(doc: &Document, d: &Node, c: &Campo) -> (String, Option<String>) {
    if let Some(n) = d.namespaces().find(|n| n.uri() == c.ns) {
        return (n.name().unwrap_or("").to_string(), None);
    }
    let occupato = |p: &str| {
        p == "xml" || p == "xmlns" || doc.descendants().filter(|n| n.is_element()).any(|n| n.namespaces().any(|x| x.name() == Some(p) && x.uri() != c.ns))
    };
    let (mut p, mut k) = (c.prefisso.to_string(), 2);
    while occupato(&p) {
        p = format!("{}{k}", c.prefisso);
        k += 1;
    }
    let dichiarazione = format!(" xmlns:{p}=\"{}\"", scappa_attributo(c.ns));
    (p, Some(dichiarazione))
}

type Tagli = Vec<(Range<usize>, String)>;

/// Inserisce il campo come ultimo figlio della Description `d` (espandendola se è auto-chiusa o vuota).
fn inserisci(xmp: &str, doc: &Document, d: &Node, c: &Campo, v: &Valore, nl: &str) -> Result<Tagli, String> {
    let (pref, decl) = prefisso_campo(doc, d, c);
    let decl = decl.unwrap_or_default();
    let dr = d.range();
    let sorgente = &xmp[dr.clone()];
    let (ind_d, passo) = (rientro_riga(xmp, dr.start), passo_di(xmp, d));
    // lo stesso rientro dei fratelli che cominciano una riga; senza fratelli, un passo più del padre
    let ind = d
        .children()
        .filter(|f| f.is_element() && inizia_riga(xmp, f.range().start))
        .last()
        .map_or_else(|| format!("{ind_d}{passo}"), |f| rientro_riga(xmp, f.range().start).to_string());
    let el = serializza(&con_prefisso(&pref, c.nome), "", prefisso_rdf(d), v, &ind, &passo, nl);
    if sorgente.ends_with("/>") {
        let chiusura = format!("</{}>", nome_tag(sorgente));
        return Ok(vec![(dr.end - 2..dr.end, format!("{decl}>{nl}{ind}{el}{nl}{ind_d}{chiusura}"))]);
    }
    let chiusura = dr.start + sorgente.rfind("</").ok_or("Description senza tag di chiusura")?;
    let inizio_figli = d.first_child().map_or(chiusura, |f| f.range().start);
    if xmp.as_bytes()[inizio_figli - 1] != b'>' {
        return Err("errore interno: fine del tag di apertura non trovata".into());
    }
    let mut tagli = vec![];
    if !decl.is_empty() {
        tagli.push((inizio_figli - 1..inizio_figli - 1, decl));
    }
    match d.children().filter(|f| !(f.is_text() && f.text().is_some_and(|t| t.trim().is_empty()))).last() {
        Some(ultimo) => tagli.push((ultimo.range().end..ultimo.range().end, format!("{nl}{ind}{el}"))),
        None => {
            // Description senza figli: subito dopo il tag di apertura; se la chiusura è sulla stessa riga la si porta a capo
            let p = dr.start + xmp[dr.start..chiusura].trim_end().len();
            let a_capo_dopo = if xmp[p..chiusura].contains('\n') { String::new() } else { format!("{nl}{ind_d}") };
            tagli.push((p..p, format!("{nl}{ind}{el}{a_capo_dopo}")));
        }
    }
    Ok(tagli)
}

/// Incolla i pezzi nuovi al posto degli intervalli tagliati.
fn cuci(xmp: &str, mut tagli: Tagli) -> Result<String, String> {
    tagli.sort_by_key(|(r, _)| (r.start, r.end));
    let (mut fuori, mut pos) = (String::with_capacity(xmp.len() + 256), 0);
    for (r, nuovo) in &tagli {
        if r.start < pos {
            return Err("errore interno: modifiche sovrapposte".into());
        }
        fuori.push_str(&xmp[pos..r.start]);
        fuori.push_str(nuovo);
        pos = r.end;
    }
    fuori.push_str(&xmp[pos..]);
    Ok(fuori)
}

fn applica(xmp: &str, c: &Campo) -> Result<String, String> {
    controlla(c)?;
    let doc = analizza(xmp)?;
    let descs = descrizioni(&doc)?;
    let esatto = matches!(c.valore, Some(Valore::Testo(_)));
    let (dove, corrente) = cerca(&descs, c.ns, c.nome, esatto);
    let voluto = c.valore.as_ref().map(Valore::voci).unwrap_or_default();
    // per un Alt contano anche le lingue, non solo i testi
    let uguale = |trovato: &[(String, String)]| match &c.valore {
        Some(Valore::Alt(l)) => trovato == l.as_slice(),
        _ => trovato.iter().map(|(_, t)| t).eq(voluto.iter()),
    };
    let mut tagli: Tagli = vec![];
    match &c.valore {
        _ if voluto.is_empty() => tagli.extend(dove.iter().map(|d| (togli(xmp, d), String::new()))),
        _ if uguale(&corrente) => return Ok(xmp.to_string()),
        Some(v) => {
            // il primo elemento si sostituisce sul posto; senza elementi, per un Testo il primo attributo cambia solo valore;
            // tutto il resto (doppioni, attributi che diventano elementi) si toglie
            let tenuto = dove.iter().position(|d| matches!(d, Dove::Elemento { .. })).or_else(|| matches!(v, Valore::Testo(_)).then_some(0).filter(|_| !dove.is_empty()));
            for (k, d) in dove.iter().enumerate() {
                match d {
                    Dove::Elemento { desc, r, dichiarazioni } if Some(k) == tenuto => {
                        let (ind, passo) = (rientro_riga(xmp, r.start), passo_di(xmp, &descs[*desc]));
                        tagli.push((r.clone(), serializza(nome_tag(&xmp[r.clone()]), dichiarazioni, prefisso_rdf(&descs[*desc]), v, ind, &passo, a_capo(xmp))));
                    }
                    Dove::Attributo { valore, .. } if Some(k) == tenuto => tagli.push((valore.clone(), scappa_attributo(&voluto[0]))),
                    _ => tagli.push((togli(xmp, d), String::new())),
                }
            }
            if tenuto.is_none() {
                let i = match dove.first() {
                    Some(Dove::Attributo { desc, .. }) => *desc,
                    _ => 0,
                };
                tagli.extend(inserisci(xmp, &doc, &descs[i], c, v, a_capo(xmp))?);
            }
        }
        None => unreachable!("voluto vuoto è già gestito"),
    }
    let nuovo = cuci(xmp, tagli)?;
    // controllo finale: ben formato, e il campo si rilegge come lo si voleva
    let doc2 = analizza(&nuovo).map_err(|e| format!("errore interno, nessuna scrittura: {e}"))?;
    if !uguale(&cerca(&descrizioni(&doc2)?, c.ns, c.nome, esatto).1) {
        return Err(format!("errore interno, nessuna scrittura: {} non si rilegge come voluto", c.nome));
    }
    Ok(nuovo)
}

/// Applica i campi al testo di un sidecar toccando solo quei campi: fuori da lì i byte restano gli stessi.
/// Se nulla cambia (valori già uguali) il testo torna identico. Un testo che non si legge come XMP è un errore.
// shortcut: l'ordine delle voci conta anche per un Bag (un Bag con le stesse voci in altro ordine viene riscritto);
// il riempimento dell'xpacket non si ricalcola (la lunghezza del file cambia); da rivedere se un programma lo pretende.
pub fn modifica(xmp: &str, campi: &[Campo]) -> Result<String, String> {
    if campi.is_empty() {
        descrizioni(&analizza(xmp)?)?;
    }
    campi.iter().try_fold(xmp.to_string(), |t, c| applica(&t, c))
}

// ---- file ----

#[derive(Debug, PartialEq)]
pub enum Aggiornamento { Creato, Aggiornato, Invariato }

#[derive(Debug, PartialEq)]
pub enum Proprietario { Assente, Nostro, DiAltri }

/// Per il resoconto prima della scrittura (D152): il sidecar manca, è nostro o è di un altro programma.
pub fn proprietario(sidecar: &Path) -> Proprietario {
    if !sidecar.exists() { Proprietario::Assente } else if nostro(sidecar) { Proprietario::Nostro } else { Proprietario::DiAltri }
}

/// Dimensione e data di modifica, per accorgersi che un altro programma ha scritto nel frattempo.
// shortcut: due scritture della stessa dimensione nello stesso tick dell'orologio del disco non si distinguono
// (exFAT: 2 secondi); se serve, confrontare anche il contenuto prima della rinomina.
#[derive(Debug, PartialEq)]
pub(crate) struct Visto { len: u64, modificato: Option<SystemTime> }

fn visto(m: &std::fs::Metadata) -> Visto {
    Visto { len: m.len(), modificato: m.modified().ok() }
}

/// Un nome corto e fisso accanto a `p` (stessa cartella, quindi stesso disco per la rinomina): allungare il nome del
/// sidecar sforerebbe i 255 byte per le foto con il nome lungo.
/// Un avanzo di un processo morto con lo stesso pid (i pid si riciclano) si salta: non deve sembrare «il sidecar c'è già».
// shortcut: gli avanzi (`.archivista-*.tmp`) di processi morti restano in cartella; cancellarli senza sapere se chi li ha creati è
// ancora vivo è peggio, quando servirà si toglieranno quelli più vecchi di un giorno.
pub(crate) fn temporaneo(p: &Path) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    loop {
        let t = p.with_file_name(format!(".archivista-{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        if std::fs::symlink_metadata(&t).is_err() {
            return t;
        }
    }
}

/// Legge il sidecar com'è (BOM e `\r\n` compresi) e segna dimensione e data viste. Non UTF-8: errore, niente conversioni.
pub(crate) fn leggi_sidecar(p: &Path) -> io::Result<(String, Visto)> {
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let v = visto(&f.metadata()?);
    let mut byte = vec![];
    f.read_to_end(&mut byte)?;
    let testo = String::from_utf8(byte).map_err(|_| Error::new(ErrorKind::InvalidData, format!("{}: non è UTF-8, non lo converto e non lo tocco", p.display())))?;
    Ok((testo, v))
}

/// Sostituisce il sidecar con `nuovo` solo se da `v` non è cambiato: temporaneo accanto (copia dell'originale, che porta
/// permessi e, su macOS, attributi estesi e ACL), sync, controllo, rinomina.
// shortcut: fuori da macOS `fs::copy` copia i permessi ma non gli attributi estesi, e il proprietario non si copia mai;
// da rivedere se qualcuno li usa sui sidecar (serve una libreria per gli xattr).
pub(crate) fn sostituisci(p: &Path, nuovo: &str, v: &Visto) -> io::Result<()> {
    let originale = std::fs::metadata(p)?;
    // i bit di modo non bastano (flag «bloccato» del Finder, file di un altro utente, ACL): si prova ad aprirlo in scrittura,
    // senza troncarlo, prima di fare il temporaneo (la copia porterebbe con sé il blocco e non si potrebbe più cancellare)
    let scrivibile = !originale.permissions().readonly() && !matches!(std::fs::OpenOptions::new().write(true).open(p), Err(e) if e.kind() == ErrorKind::PermissionDenied);
    if !scrivibile {
        return Err(Error::new(ErrorKind::PermissionDenied, format!("{}: è in sola lettura o bloccato, non lo tocco", p.display())));
    }
    let tmp = temporaneo(p);
    let esito = (|| {
        std::fs::copy(p, &tmp)?;
        let mut f = std::fs::OpenOptions::new().write(true).truncate(true).open(&tmp)?;
        f.write_all(nuovo.as_bytes())?;
        f.sync_all()?;
        drop(f);
        // l'ultimo controllo sta subito prima della rinomina: resta una finestra di millisecondi, non ore
        if visto(&std::fs::metadata(p)?) != *v {
            return Err(Error::new(ErrorKind::Other, format!("{}: è cambiato mentre lo aggiornavo, riprova", p.display())));
        }
        std::fs::rename(&tmp, p)
    })();
    std::fs::remove_file(&tmp).ok(); // il temporaneo va via in ogni caso
    esito
}

/// Crea il sidecar senza mai sovrascriverne uno che compare all'ultimo momento (stessa tecnica di `crea`).
fn crea_nuovo(p: &Path, testo: &str) -> io::Result<()> {
    let tmp = temporaneo(p);
    let esito = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(testo.as_bytes())?;
        f.sync_all()?;
        match std::fs::hard_link(&tmp, p) {
            Err(x) if x.kind() != ErrorKind::AlreadyExists => {
                // dischi senza collegamenti (exFAT, forse SMB): create_new dà la stessa garanzia di non sovrascrivere
                let mut g = std::fs::OpenOptions::new().write(true).create_new(true).open(p)?;
                g.write_all(testo.as_bytes())?;
                g.sync_all()
            }
            r => r,
        }
    })();
    std::fs::remove_file(&tmp).ok();
    esito.map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => Error::new(ErrorKind::AlreadyExists, format!("{}: è comparso mentre lo creavo, riprova", p.display())),
        _ => e,
    })
}

/// Aggiorna il sidecar accanto alla foto toccando solo i campi dati (o lo crea se manca). Non tocca mai la foto.
/// Se nulla cambia il file non si riscrive (la data di modifica resta). Un sidecar illeggibile o non UTF-8 è un errore e resta com'è.
// shortcut: un sidecar che è un collegamento simbolico viene sostituito da un file vero; da rivedere se qualcuno li usa.
pub fn aggiorna(foto: &Path, campi: &[Campo]) -> io::Result<Aggiornamento> {
    aggiorna_con(foto, |_| Ok(campi.to_vec()))
}

/// Come `aggiorna`, ma i campi si decidono dal testo del sidecar appena letto: se il file cambia fra quella lettura e la
/// scrittura è un errore, quindi una parola messa nel frattempo da un altro programma non si perde.
pub fn aggiorna_con<'a>(foto: &Path, campi: impl FnOnce(&str) -> Result<Vec<Campo<'a>>, String>) -> io::Result<Aggiornamento> {
    aggiorna_con_stato(foto, |xmp, _| campi(xmp))
}

/// Il booleano indica che il sidecar non esisteva alla lettura. Il chiamante
/// può inizializzarlo senza una seconda verifica del percorso, mantenendo la
/// garanzia di non sovrascrivere un sidecar che compare durante la scrittura.
pub(crate) fn aggiorna_con_stato<'a>(foto: &Path, campi: impl FnOnce(&str, bool) -> Result<Vec<Campo<'a>>, String>) -> io::Result<Aggiornamento> {
    if !foto.is_file() {
        return Err(Error::new(ErrorKind::NotFound, format!("{}: la foto non c'è", foto.display())));
    }
    let p = percorso(foto);
    let (attuale, visto) = match leggi_sidecar(&p) {
        Ok((t, v)) => (t, Some(v)),
        Err(e) if e.kind() == ErrorKind::NotFound => (VUOTO.to_string(), None),
        Err(e) => return Err(e),
    };
    let nuovo = campi(&attuale, visto.is_none()).and_then(|c| modifica(&attuale, &c)).map_err(|m| Error::new(ErrorKind::InvalidData, format!("{}: {m}", p.display())))?;
    if nuovo == attuale {
        return Ok(Aggiornamento::Invariato); // anche con il sidecar assente: nulla da scrivere, nessun file vuoto
    }
    match visto {
        Some(v) => sostituisci(&p, &nuovo, &v).map(|_| Aggiornamento::Aggiornato),
        None => crea_nuovo(&p, &nuovo).map(|_| Aggiornamento::Creato),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    // ---- fixture sintetiche, fedeli a ciò che scrivono i programmi veri ----

    fn darktable() -> String {
        let pad = " ".repeat(100);
        r#"<?xpacket begin="@BOM@" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 4.4.0-Exiv2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/"
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:darktable="http://darktable.sf.net/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
   xmpMM:DerivedFrom="DSC_0001.NEF"
   xmp:Rating="1"
   darktable:xmp_version="5"
   darktable:raw_params="0"
   darktable:auto_presets_applied="1"
   darktable:history_end="2"
   darktable:iop_order_version="2">
   <darktable:masks_history>
    <rdf:Seq/>
   </darktable:masks_history>
   <darktable:history>
    <rdf:Seq>
     <rdf:li
      darktable:num="0"
      darktable:operation="exposure"
      darktable:enabled="1"
      darktable:modversion="6"
      darktable:params="000000000000803f0000000000000000000000000000803f"
      darktable:multi_name=""
      darktable:multi_priority="0"
      darktable:blendop_version="11"
      darktable:blendop_params="gz11eJxjYGBgYGCAAQ"/>
     <rdf:li
      darktable:num="1"
      darktable:operation="colorin"
      darktable:enabled="1"
      darktable:modversion="7"
      darktable:params="gz48eJxjYGBgYGBgAAABAAAB"
      darktable:multi_name=""
      darktable:multi_priority="0"/>
    </rdf:Seq>
   </darktable:history>
   <dc:subject>
    <rdf:Bag>
     <rdf:li>vecchia</rdf:li>
     <rdf:li>di darktable</rdf:li>
    </rdf:Bag>
   </dc:subject>
   <lr:hierarchicalSubject>
    <rdf:Bag>
     <rdf:li>Contenuto|vecchia</rdf:li>
    </rdf:Bag>
   </lr:hierarchicalSubject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
@PAD@
<?xpacket end="w"?>
"#
        .replace("@BOM@", "\u{feff}")
        .replace("@PAD@", &format!("{pad}\n{pad}\n{pad}"))
    }

    fn lightroom() -> String {
        r#"<?xpacket begin="@BOM@" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 7.0-c000 1.000000, 0000/00/00-00:00:00        ">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/"
    xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/"
    xmlns:stEvt="http://ns.adobe.com/xap/1.0/sType/ResourceEvent#"
    xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
   xmp:Rating="3"
   xmp:CreatorTool="Adobe Photoshop Lightroom Classic 12.0 (Macintosh)"
   photoshop:DateCreated="2020-01-01T10:00:00"
   crs:Version="15.0"
   crs:Exposure2012="+0.35"
   xmpMM:DocumentID="xmp.did:00000000-0000-0000-0000-000000000000">
   <dc:description>
    <rdf:Alt>
     <rdf:li xml:lang="x-default">Un'ora prima del tramonto</rdf:li>
    </rdf:Alt>
   </dc:description>
   <dc:subject>
    <rdf:Bag>
     <rdf:li>mare</rdf:li>
     <rdf:li>barca</rdf:li>
    </rdf:Bag>
   </dc:subject>
   <lr:hierarchicalSubject>
    <rdf:Bag>
     <rdf:li>Luoghi|mare</rdf:li>
    </rdf:Bag>
   </lr:hierarchicalSubject>
   <xmpMM:History>
    <rdf:Seq>
     <rdf:li rdf:parseType="Resource">
      <stEvt:action>saved</stEvt:action>
      <stEvt:changed>/metadata</stEvt:changed>
      <stEvt:when>2020-01-01T10:00:00+01:00</stEvt:when>
     </rdf:li>
    </rdf:Seq>
   </xmpMM:History>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>
"#
        .replace("@BOM@", "\u{feff}")
    }

    fn exiftool() -> String {
        r#"<?xpacket begin='@BOM@' id='W5M0MpCehiHzreSzNTczkc9d'?>
<x:xmpmeta xmlns:x='adobe:ns:meta/' x:xmptk='Image::ExifTool 12.50'>
<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>

<rdf:Description rdf:about=''
  xmlns:xmp='http://ns.adobe.com/xap/1.0/'>
 <xmp:Rating>2</xmp:Rating>
 <xmp:CreatorTool>Fotocamera</xmp:CreatorTool>
</rdf:Description>

<rdf:Description rdf:about=''
  xmlns:dc='http://purl.org/dc/elements/1.1/'>
 <dc:subject>
  <rdf:Bag>
   <rdf:li>cane</rdf:li>
  </rdf:Bag>
 </dc:subject>
</rdf:Description>

<rdf:Description rdf:about=''
  xmlns:lr='http://ns.adobe.com/lightroom/1.0/'>
 <lr:hierarchicalSubject>
  <rdf:Bag>
   <rdf:li>Animali|cane</rdf:li>
  </rdf:Bag>
 </lr:hierarchicalSubject>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end='w'?>
"#
        .replace("@BOM@", "\u{feff}")
    }

    /// Description con dc:subject vuoto in due forme, e una lista di testo semplice senza contenitore.
    fn vuoti() -> String {
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 5.1.2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:lr="http://ns.adobe.com/lightroom/1.0/">
   <dc:subject/>
   <lr:hierarchicalSubject><rdf:Bag/></lr:hierarchicalSubject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#
        .to_string()
    }

    fn auto_chiuso() -> String {
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 5.1.2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="4"/>
 </rdf:RDF>
</x:xmpmeta>
"#
        .to_string()
    }

    fn con_tab() -> String {
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\t<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\t\t<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\t\t\t<dc:subject>\n\t\t\t\t<rdf:Bag>\n\t\t\t\t\t<rdf:li>x</rdf:li>\n\t\t\t\t</rdf:Bag>\n\t\t\t</dc:subject>\n\t\t</rdf:Description>\n\t</rdf:RDF>\n</x:xmpmeta>\n".to_string()
    }

    fn con_accenti() -> String {
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
   <dc:subject>
    <rdf:Bag>
     <rdf:li>caffè &amp; città</rdf:li>
     <rdf:li>&lt;sole&gt; &quot;alto&quot; l'estate</rdf:li>
    </rdf:Bag>
   </dc:subject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#
        .to_string()
    }

    /// (nome, testo, il testo ha un Description auto-chiuso o vuoto che si espande)
    fn tutte() -> Vec<(&'static str, String)> {
        let dt = darktable();
        vec![
            ("darktable", dt.clone()),
            ("lightroom", lightroom()),
            ("exiftool", exiftool()),
            ("vuoti", vuoti()),
            ("tab", con_tab()),
            ("accenti", con_accenti()),
            ("crlf", dt.replace('\n', "\r\n")),
            ("bom", format!("\u{feff}{}", lightroom())),
            ("bom+crlf", format!("\u{feff}{}", exiftool().replace('\n', "\r\n"))),
        ]
    }

    const SPECIALI: &str = "Éra & <più> \"x\" l'estate";

    fn campi<'a>() -> Vec<Campo<'a>> {
        vec![
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["albero".into(), SPECIALI.into(), "città".into()])) },
            Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(vec!["Contenuto|natura|albero".into()])) },
            Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "rifiutate", valore: Some(Valore::Bag(vec!["gatto".into(), "tavolo".into()])) },
        ]
    }

    const DICHIARAZIONE: &str = " xmlns:archivista=\"https://archivista.app/ns/1.0/\"";
    const DICHIARAZIONI: [&str; 3] = [DICHIARAZIONE, " xmlns:dc=\"http://purl.org/dc/elements/1.1/\"", " xmlns:lr=\"http://ns.adobe.com/lightroom/1.0/\""];

    /// Il testo senza i campi toccati (gli elementi, tagliati esatti) e senza righe vuote, per confrontare tutto il resto
    /// byte per byte, senza un parser che normalizza.
    fn fuori(t: &str, aggiunte: &[&str]) -> String {
        let doc = Document::parse(t).unwrap();
        let mut r: Vec<Range<usize>> = doc
            .descendants()
            .filter(|n| n.is_element() && n.parent().is_some_and(|p| e_rdf(&p, "Description")))
            .filter(|n| {
                let q = (n.tag_name().namespace().unwrap_or(""), n.tag_name().name());
                [(NS_DC, "subject"), (NS_LR, "hierarchicalSubject"), (NS_ARCHIVISTA, "rifiutate")].contains(&q)
            })
            .map(|n| n.range())
            .collect();
        r.sort_by_key(|x| x.start);
        let (mut s, mut pos) = (String::new(), 0);
        for x in r {
            s += &t[pos..x.start];
            pos = x.end;
        }
        s += &t[pos..];
        aggiunte.iter().fold(s, |s, d| s.replace(d, "")).split_inclusive('\n').filter(|l| !l.trim().is_empty()).collect()
    }

    // ---- (a) fuori dai campi toccati i byte restano gli stessi ----

    #[test]
    fn fuori_dai_campi_toccati_nulla_cambia() {
        for (nome, prima) in tutte() {
            let dopo = modifica(&prima, &campi()).unwrap_or_else(|e| panic!("{nome}: {e}"));
            assert_ne!(prima, dopo, "{nome}");
            let senza_bom = |s: &str| s.trim_start_matches('\u{feff}').to_string();
            // le sole dichiarazioni di namespace che mancavano e servono ai campi nuovi si possono aggiungere sul tag
            let aggiunte: Vec<&str> = DICHIARAZIONI.iter().copied().filter(|d| !prima.contains(d)).collect();
            assert_eq!(fuori(&senza_bom(&prima), &[]), fuori(&senza_bom(&dopo), &aggiunte), "{nome}: qualcosa fuori dai campi è cambiato");
            assert_eq!(dopo.starts_with('\u{feff}'), prima.starts_with('\u{feff}'), "{nome}: BOM");
            if prima.contains("\r\n") {
                assert_eq!(dopo.matches('\n').count(), dopo.matches("\r\n").count(), "{nome}: righe senza \\r\\n");
            } else {
                assert!(!dopo.contains('\r'), "{nome}");
            }
        }
    }

    // ---- (b) il risultato rianalizzato dà le liste attese ----

    #[test]
    fn il_risultato_si_rilegge() {
        for (nome, prima) in tutte() {
            let dopo = modifica(&prima, &campi()).unwrap();
            assert_eq!(leggi_lista(&dopo, NS_DC, "subject").unwrap(), ["albero", SPECIALI, "città"], "{nome}");
            assert_eq!(leggi_lista(&dopo, NS_LR, "hierarchicalSubject").unwrap(), ["Contenuto|natura|albero"], "{nome}");
            assert_eq!(leggi_lista(&dopo, NS_ARCHIVISTA, "rifiutate").unwrap(), ["gatto", "tavolo"], "{nome}");
        }
    }

    #[test]
    fn campo_nel_description_giusto_e_sul_posto() {
        // exiftool: dc nel secondo Description, lr nel terzo; il campo nuovo va nel primo
        let dopo = modifica(&exiftool(), &campi()).unwrap();
        let doc = Document::parse(&dopo).unwrap();
        let nomi: Vec<Vec<String>> = descrizioni(&doc).unwrap().iter().map(|d| d.children().filter(|c| c.is_element()).map(|c| c.tag_name().name().to_string()).collect()).collect();
        assert_eq!(nomi, [vec!["Rating", "CreatorTool", "rifiutate"], vec!["subject"], vec!["hierarchicalSubject"]]);
        assert!(dopo.contains(" <archivista:rifiutate>\n  <rdf:Bag>\n   <rdf:li>gatto</rdf:li>\n"), "rientro dei fratelli: {dopo}");
    }

    // ---- (c) idempotenza ----

    #[test]
    fn due_volte_e_uguale_a_una() {
        for (nome, prima) in tutte().into_iter().chain([("auto_chiuso", auto_chiuso())]) {
            let una = modifica(&prima, &campi()).unwrap();
            assert_eq!(modifica(&una, &campi()).unwrap(), una, "{nome}");
        }
    }

    #[test]
    fn valori_gia_uguali_lasciano_il_testo_identico() {
        let t = darktable();
        let uguali = [
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Seq(vec!["vecchia".into(), "di darktable".into()])) }, // altro contenitore, stesse voci
            Campo { ns: NS_XMP, prefisso: "xmp", nome: "Rating", valore: Some(Valore::Testo("1".into())) },
            Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "assente", valore: None },
        ];
        assert_eq!(modifica(&t, &uguali).unwrap(), t);
        assert_eq!(modifica(&t, &[]).unwrap(), t);
        assert!(modifica("di darktable", &[]).is_err(), "anche senza campi un testo non XMP è un errore");
    }

    // ---- (d) togliere un campo ----

    #[test]
    fn toglie_il_campo_senza_righe_vuote() {
        let tolto = |ns, p, n| Campo { ns, prefisso: p, nome: n, valore: None };
        let dopo = modifica(&exiftool(), &[tolto(NS_DC, "dc", "subject")]).unwrap();
        let atteso = exiftool().replace(" <dc:subject>\n  <rdf:Bag>\n   <rdf:li>cane</rdf:li>\n  </rdf:Bag>\n </dc:subject>\n", "");
        assert_eq!(dopo, atteso);
        assert_eq!(leggi_lista(&dopo, NS_DC, "subject").unwrap(), Vec::<String>::new());
        // lista vuota = togliere; campo assente = nulla da fare; elemento vuoto = si toglie anche lui
        let vuota = Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(vec![])) };
        assert!(!modifica(&darktable(), &[vuota]).unwrap().contains("hierarchicalSubject"));
        let assente = tolto(NS_ARCHIVISTA, "archivista", "rifiutate");
        assert_eq!(modifica(&darktable(), &[assente]).unwrap(), darktable());
        let senza = modifica(&vuoti(), &[tolto(NS_DC, "dc", "subject"), tolto(NS_LR, "lr", "hierarchicalSubject")]).unwrap();
        assert_eq!(senza, "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"XMP Core 5.1.2\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:lr=\"http://ns.adobe.com/lightroom/1.0/\">\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n");
    }

    #[test]
    fn toglie_un_attributo() {
        let dopo = modifica(&darktable(), &[Campo { ns: NS_XMP, prefisso: "xmp", nome: "Rating", valore: None }]).unwrap();
        assert_eq!(dopo, darktable().replace("\n   xmp:Rating=\"1\"", ""));
    }

    // ---- attributi, espansioni, prefissi ----

    #[test]
    fn cambia_solo_il_valore_dell_attributo() {
        let r = |v: &str| Campo { ns: NS_XMP, prefisso: "xmp", nome: "Rating", valore: Some(Valore::Testo(v.into())) };
        let dopo = modifica(&darktable(), &[r("5")]).unwrap();
        assert_eq!(dopo, darktable().replace("xmp:Rating=\"1\"", "xmp:Rating=\"5\""));
        // valore con caratteri da scappare dentro un attributo
        let dopo = modifica(&darktable(), &[r("a \"b\" & <c>\nd")]).unwrap();
        assert_eq!(leggi_testo(&dopo, NS_XMP, "Rating").unwrap().as_deref(), Some("a \"b\" & <c>\nd"));
        // un elemento semplice (exiftool) si sostituisce sul posto
        let dopo = modifica(&exiftool(), &[r("5")]).unwrap();
        assert_eq!(dopo, exiftool().replace("<xmp:Rating>2</xmp:Rating>", "<xmp:Rating>5</xmp:Rating>"));
    }

    #[test]
    fn una_lista_al_posto_di_un_attributo_diventa_elemento() {
        let t = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n   dc:subject=\"uno\"\n   dc:format=\"image/jpeg\">\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n";
        assert_eq!(leggi_lista(t, NS_DC, "subject").unwrap(), ["uno"]);
        let c = Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["uno".into(), "due".into()])) };
        let dopo = modifica(t, &[c]).unwrap();
        assert_eq!(dopo, "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n   dc:format=\"image/jpeg\">\n   <dc:subject>\n    <rdf:Bag>\n     <rdf:li>uno</rdf:li>\n     <rdf:li>due</rdf:li>\n    </rdf:Bag>\n   </dc:subject>\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n");
    }

    #[test]
    fn espande_il_description_auto_chiuso() {
        let dopo = modifica(&auto_chiuso(), &campi()[..1]).unwrap();
        let atteso = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 5.1.2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="4" xmlns:dc="http://purl.org/dc/elements/1.1/">
   <dc:subject>
    <rdf:Bag>
     <rdf:li>albero</rdf:li>
     <rdf:li>Éra &amp; &lt;più&gt; &quot;x&quot; l'estate</rdf:li>
     <rdf:li>città</rdf:li>
    </rdf:Bag>
   </dc:subject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;
        assert_eq!(dopo, atteso);
        // Description vuoto con la chiusura sulla stessa riga
        let t = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n<rdf:Description rdf:about=\"\"></rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n";
        let dopo = modifica(t, &[Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "nota", valore: Some(Valore::Testo("ciao".into())) }]).unwrap();
        assert_eq!(dopo, "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n<rdf:Description rdf:about=\"\" xmlns:archivista=\"https://archivista.app/ns/1.0/\">\n <archivista:nota>ciao</archivista:nota>\n</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n");
    }

    #[test]
    fn usa_il_prefisso_gia_dichiarato_anche_se_diverso() {
        let t = con_accenti().replace("xmlns:dc=", "xmlns:dublin=").replace("<dc:", "<dublin:").replace("</dc:", "</dublin:");
        let nuovo = Campo { ns: NS_DC, prefisso: "dc", nome: "description", valore: Some(Valore::Alt(vec![("x-default".into(), "Una nota".into())])) };
        let dopo = modifica(&t, &[nuovo]).unwrap();
        assert!(dopo.contains("<dublin:description>") && dopo.contains("<rdf:li xml:lang=\"x-default\">Una nota</rdf:li>") && !dopo.contains("xmlns:dc="), "{dopo}");
        assert_eq!(leggi_lista(&dopo, NS_DC, "description").unwrap(), ["Una nota"]);
        // anche un campo esistente con prefisso strano si sostituisce con quello
        let c = Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["x".into()])) };
        assert!(modifica(&t, &[c]).unwrap().contains("<dublin:subject>\n    <rdf:Bag>\n     <rdf:li>x</rdf:li>"));
    }

    // ---- (e) valori e prefissi non ammessi ----

    #[test]
    fn rifiuta_caratteri_vietati_e_nomi_strani() {
        let t = darktable();
        let con = |v: Valore| Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(v) };
        assert!(modifica(&t, &[con(Valore::Bag(vec!["a\u{1}b".into()]))]).unwrap_err().contains("caratteri non ammessi"));
        assert!(modifica(&t, &[con(Valore::Testo("a\u{ffff}".into()))]).is_err());
        let strano = Campo { ns: NS_DC, prefisso: "dc", nome: "a b", valore: None };
        assert!(modifica(&t, &[strano]).is_err());
        let strano = Campo { ns: NS_DC, prefisso: "1", nome: "a", valore: None };
        assert!(modifica(&t, &[strano]).is_err());
        let strano = Campo { ns: "", prefisso: "dc", nome: "a", valore: None };
        assert!(modifica(&t, &[strano]).is_err());
    }

    #[test]
    fn prefisso_occupato_da_un_altro_namespace() {
        // «archivista» è già di un altro programma: il nostro campo prende «archivista2»
        let t = darktable().replace("xmlns:lr=", "xmlns:archivista=\"http://esempio.test/altro/\"\n    xmlns:lr=");
        let dopo = modifica(&t, &campi()[2..]).unwrap();
        assert!(dopo.contains("xmlns:archivista2=\"https://archivista.app/ns/1.0/\"") && dopo.contains("<archivista2:rifiutate>"), "{dopo}");
        assert_eq!(leggi_lista(&dopo, NS_ARCHIVISTA, "rifiutate").unwrap(), ["gatto", "tavolo"]);
        assert_eq!(leggi_lista(&dopo, "http://esempio.test/altro/", "rifiutate").unwrap(), Vec::<String>::new());
        assert_eq!(modifica(&dopo, &campi()[2..]).unwrap(), dopo, "la seconda volta riconosce il prefisso già dichiarato");
    }

    #[test]
    fn xml_rotto_o_senza_description_e_un_errore() {
        assert!(modifica("di darktable", &campi()).is_err());
        assert!(modifica("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>", &campi()).unwrap_err().contains("rdf:Description"));
        assert!(modifica(&darktable().replace("</x:xmpmeta>", ""), &campi()).is_err());
        assert!(leggi_lista("<a>", NS_DC, "subject").is_err());
    }

    // ---- (g) ordine e rientri di ciò che non si tocca ----

    #[test]
    fn ordine_e_rientri_dei_campi_non_toccati() {
        let prima = lightroom();
        let dopo = modifica(&prima, &campi()).unwrap();
        let righe = |t: &str, fuori_dai: &[&str]| -> Vec<String> {
            let mut dentro = false;
            t.lines()
                .filter(|l| {
                    let apre = fuori_dai.iter().any(|n| l.trim_start().starts_with(&format!("<{n}>")));
                    let chiude = fuori_dai.iter().any(|n| l.trim_start().starts_with(&format!("</{n}>")));
                    let tieni = !dentro && !apre && !chiude;
                    if apre { dentro = true }
                    if chiude { dentro = false }
                    tieni
                })
                .map(String::from)
                .collect()
        };
        let toccati = ["dc:subject", "lr:hierarchicalSubject", "archivista:rifiutate"];
        assert_eq!(righe(&prima, &toccati), righe(&dopo.replace(DICHIARAZIONE, ""), &toccati));
        // la storia di Lightroom resta l'ultimo figlio vecchio, il campo nuovo viene dopo, con lo stesso rientro
        assert!(dopo.contains("   </xmpMM:History>\n   <archivista:rifiutate>\n"), "{dopo}");
    }

    #[test]
    fn con_tab_i_campi_nuovi_usano_i_tab() {
        let dopo = modifica(&con_tab(), &campi()[2..]).unwrap();
        assert!(dopo.contains("\t\t\t<archivista:rifiutate>\n\t\t\t\t<rdf:Bag>\n\t\t\t\t\t<rdf:li>gatto</rdf:li>"), "{dopo}");
    }

    #[test]
    fn il_bom_non_sposta_gli_intervalli() {
        let t = format!("\u{feff}{}", lightroom());
        let doc = Document::parse(&t).unwrap();
        let (r, _) = (doc.root_element().range(), 0);
        assert!(t[r.start..].starts_with("<x:xmpmeta"), "gli intervalli sono sul testo originale con il BOM");
    }

    // ---- unisci (come ScritturaTests di FotoTag) ----

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn unisci_tiene_le_parole_altrui() {
        let r = unisci(&v(&["Mario", "vecchia", "mare"]), &v(&["vecchia", "mare"]), &v(&["mare", "spiaggia"]));
        assert_eq!(r, ["Mario", "mare", "spiaggia"]);
    }

    #[test]
    fn unisci_senza_doppioni() {
        assert_eq!(unisci(&[], &[], &v(&["a", "b", "a"])), ["a", "b"]);
    }

    #[test]
    fn unisci_riconosce_la_stessa_parola_scritta_con_accento_scomposto() {
        let (nfc, nfd) = ("citt\u{e0}", "citta\u{300}");
        assert_eq!(unisci(&v(&[nfd]), &[], &v(&[nfc])), [nfc], "una voce sola, non due uguali a video");
        // la parola che avevamo scritto noi, risalvata da un altro programma in NFD, si riconosce ancora come nostra
        assert!(unisci(&v(&["Mario", nfd]), &v(&[nfc]), &[]) == ["Mario"]);
        assert_eq!(unisci(&[], &[], &v(&[nfc, nfd])), [nfc]);
    }

    #[test]
    fn testo_di_soli_spazi_toglie_il_campo_come_il_testo_vuoto() {
        let nota = |t: &str| Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "nota", valore: Some(Valore::Testo(t.into())) };
        let voto = |t: &str| Campo { ns: NS_XMP, prefisso: "xmp", nome: "Rating", valore: Some(Valore::Testo(t.into())) };
        for t in [" ", "\n", "  \t "] {
            let con_nota = modifica(&darktable(), &[nota("scelta")]).unwrap();
            let senza = modifica(&con_nota, &[nota(t)]).unwrap();
            assert_eq!(leggi_testo(&senza, NS_ARCHIVISTA, "nota").unwrap(), None, "{t:?}");
            let senza_voto = modifica(&darktable(), &[voto(t)]).unwrap(); // qui il voto è un attributo
            assert_eq!(leggi_testo(&senza_voto, NS_XMP, "Rating").unwrap(), None, "{t:?}");
            assert_eq!(modifica(&darktable(), &[nota(t)]).unwrap(), darktable(), "niente da togliere: il testo resta identico");
        }
    }

    // ---- (f) file veri in cartella temporanea ----

    fn cartella(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("archivista-xmp-{nome}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn foto_in(dir: &Path, nome: &str) -> PathBuf {
        let f = dir.join(nome);
        std::fs::write(&f, b"finta").unwrap();
        f
    }

    fn file_in(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn aggiorna_crea_aggiorna_invariato() {
        let dir = cartella("ciclo");
        let foto = foto_in(&dir, "a.jpg");
        let p = percorso(&foto);
        assert_eq!(proprietario(&p), Proprietario::Assente);
        // nulla da scrivere: nessun file
        assert_eq!(aggiorna(&foto, &[]).unwrap(), Aggiornamento::Invariato);
        assert!(!p.exists());
        assert_eq!(aggiorna(&foto, &campi()).unwrap(), Aggiornamento::Creato);
        assert_eq!(proprietario(&p), Proprietario::Nostro);
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains("x:xmptk=\"Archivista\"") && t.contains("<archivista:rifiutate>"));
        assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["albero", SPECIALI, "città"]);
        // invariato: il file non si riscrive (data di modifica e contenuto)
        let vecchia = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(vecchia).unwrap();
        assert_eq!(aggiorna(&foto, &campi()).unwrap(), Aggiornamento::Invariato);
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), vecchia);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), t);
        // aggiornato
        let nuovo = [Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["solo".into()])) }];
        assert_eq!(aggiorna(&foto, &nuovo).unwrap(), Aggiornamento::Aggiornato);
        let t2 = std::fs::read_to_string(&p).unwrap();
        assert_eq!(leggi_lista(&t2, NS_DC, "subject").unwrap(), ["solo"]);
        assert_eq!(leggi_lista(&t2, NS_ARCHIVISTA, "rifiutate").unwrap(), ["gatto", "tavolo"], "gli altri campi restano");
        assert_eq!(std::fs::read(&foto).unwrap(), b"finta", "la foto non si tocca");
        assert_eq!(file_in(&dir), 2, "niente temporanei rimasti");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn aggiorna_non_sovrascrive_un_sidecar_che_compare_all_ultimo() {
        let dir = cartella("ultimo");
        let p = dir.join("a.jpg.xmp");
        std::fs::write(&p, "arrivato adesso").unwrap();
        assert_eq!(crea_nuovo(&p, "il nostro").unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "arrivato adesso");
        assert_eq!(file_in(&dir), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn aggiorna_un_sidecar_altrui_e_tiene_bom_crlf_e_permessi() {
        let dir = cartella("altrui");
        let foto = foto_in(&dir, "DSC_0001.jpg");
        let p = percorso(&foto);
        let originale = format!("\u{feff}{}", darktable().replace('\n', "\r\n"));
        std::fs::write(&p, &originale).unwrap();
        assert_eq!(proprietario(&p), Proprietario::DiAltri);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        assert_eq!(aggiorna(&foto, &campi()).unwrap(), Aggiornamento::Aggiornato);
        assert_eq!(proprietario(&p), Proprietario::DiAltri, "resta di darktable");
        let byte = std::fs::read(&p).unwrap();
        assert!(byte.starts_with(&[0xEF, 0xBB, 0xBF]));
        let t = String::from_utf8(byte).unwrap();
        assert!(t.contains("darktable:operation=\"colorin\"") && t.contains("xmp:Rating=\"1\""));
        assert_eq!(t.matches('\n').count(), t.matches("\r\n").count());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o640);
        }
        assert_eq!(file_in(&dir), 2, "niente temporanei rimasti");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn un_avanzo_con_lo_stesso_pid_non_fa_credere_che_il_sidecar_ci_sia() {
        let dir = cartella("avanzo");
        let foto = foto_in(&dir, "a.jpg");
        // un processo precedente con lo stesso pid è morto lasciando i suoi temporanei (qualunque contatore)
        let avanzi: Vec<_> = (0..1000).map(|n| dir.join(format!(".archivista-{}-{n}.tmp", std::process::id()))).collect();
        for a in &avanzi {
            std::fs::write(a, b"avanzo").unwrap();
        }
        assert_eq!(aggiorna(&foto, &campi()).unwrap(), Aggiornamento::Creato);
        assert_eq!(crea_nuovo(&dir.join("b.jpg.xmp"), "x").unwrap(), ());
        assert_eq!(file_in(&dir), 1000 + 3, "gli avanzi altrui non si toccano, il nostro temporaneo va via");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sidecar_in_sola_lettura_non_si_tocca() {
        let dir = cartella("sola-lettura");
        let foto = foto_in(&dir, "a.jpg");
        let p = percorso(&foto);
        std::fs::write(&p, darktable()).unwrap();
        let mut perm = std::fs::metadata(&p).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&p, perm).unwrap();
        assert_eq!(aggiorna(&foto, &campi()).unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), darktable());
        assert_eq!(file_in(&dir), 2);
        let mut perm = std::fs::metadata(&p).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        std::fs::set_permissions(&p, perm).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sidecar_illeggibile_resta_intatto() {
        let dir = cartella("illeggibile");
        let foto = foto_in(&dir, "a.jpg");
        let p = percorso(&foto);
        for contenuto in [&b"di darktable"[..], b"", b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>", b"\xff\xfe<\0x\0>\0", b"<a>\xc3\x28</a>"] {
            std::fs::write(&p, contenuto).unwrap();
            let e = aggiorna(&foto, &campi()).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::InvalidData, "{contenuto:?}");
            assert_eq!(std::fs::read(&p).unwrap(), contenuto);
            assert_eq!(file_in(&dir), 2, "niente temporanei rimasti");
        }
        assert_eq!(aggiorna(&dir.join("manca.jpg"), &campi()).unwrap_err().kind(), ErrorKind::NotFound);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn un_valore_vietato_non_scrive_nulla() {
        let dir = cartella("vietato");
        let foto = foto_in(&dir, "a.jpg");
        let c = [Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["a\u{1}".into()])) }];
        assert_eq!(aggiorna(&foto, &c).unwrap_err().kind(), ErrorKind::InvalidData);
        assert_eq!(file_in(&dir), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sidecar_compare_durante_inizializzazione_non_si_sovrascrive() {
        let dir = cartella("inizializzazione-concorrente");
        let foto = foto_in(&dir, "a.jpg");
        let p = percorso(&foto);
        let originale = darktable();
        let esito = aggiorna_con_stato(&foto, |_, nuovo| {
            assert!(nuovo);
            std::fs::write(&p, &originale).unwrap();
            Ok(campi())
        });
        assert_eq!(esito.unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), originale);
        assert_eq!(file_in(&dir), 2);
        // Il prossimo tentativo vede lo stato nuovo e non deve reinizializzare.
        aggiorna_con_stato(&foto, |_, nuovo| {
            assert!(!nuovo);
            Ok(vec![])
        }).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn modifica_concorrente_fra_lettura_e_rinomina() {
        let dir = cartella("concorrente");
        let foto = foto_in(&dir, "a.jpg");
        let p = percorso(&foto);
        std::fs::write(&p, darktable()).unwrap();
        // 1) darktable riscrive il file (dimensione diversa) dopo la nostra lettura
        let (testo, visto_prima) = leggi_sidecar(&p).unwrap();
        let nuovo = modifica(&testo, &campi()).unwrap();
        let di_darktable = format!("{}<!-- cambiato -->\n", darktable());
        std::fs::write(&p, &di_darktable).unwrap();
        let e = sostituisci(&p, &nuovo, &visto_prima).unwrap_err();
        assert!(e.to_string().contains("cambiato mentre lo aggiornavo, riprova"), "{e}");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), di_darktable, "il file dell'altro programma resta com'è");
        assert_eq!(file_in(&dir), 2, "il temporaneo si toglie");
        // 2) stessa dimensione, cambia solo la data
        let (testo, visto_prima) = leggi_sidecar(&p).unwrap();
        let nuovo = modifica(&testo, &campi()).unwrap();
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200)).unwrap();
        drop(f);
        assert!(sostituisci(&p, &nuovo, &visto_prima).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), di_darktable);
        assert_eq!(file_in(&dir), 2);
        // 3) niente di cambiato: la sostituzione riesce
        let (testo, visto_ora) = leggi_sidecar(&p).unwrap();
        sostituisci(&p, &modifica(&testo, &campi()).unwrap(), &visto_ora).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("archivista:rifiutate"));
        assert_eq!(file_in(&dir), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // ---- rilievi della revisione ----

    #[test]
    fn alt_con_piu_lingue_conserva_xml_lang() {
        let t = lightroom().replace(
            "<rdf:li xml:lang=\"x-default\">Un'ora prima del tramonto</rdf:li>",
            "<rdf:li xml:lang=\"x-default\">Sunset</rdf:li>\n     <rdf:li xml:lang=\"it-IT\">Tramonto</rdf:li>",
        );
        let mut voci = leggi_alt(&t, NS_DC, "description").unwrap();
        assert_eq!(voci, [("x-default".to_string(), "Sunset".to_string()), ("it-IT".to_string(), "Tramonto".to_string())]);
        voci.push(("fr".into(), "nuova".into()));
        let alt = |v| Campo { ns: NS_DC, prefisso: "dc", nome: "description", valore: Some(Valore::Alt(v)) };
        let dopo = modifica(&t, &[alt(voci.clone())]).unwrap();
        assert!(dopo.contains("<rdf:li xml:lang=\"fr\">nuova</rdf:li>"), "{dopo}");
        assert_eq!(leggi_alt(&dopo, NS_DC, "description").unwrap(), voci);
        // stessi testi, lingue diverse: non è un'identità
        let altre: Vec<_> = voci.iter().map(|(_, t)| ("de".to_string(), t.clone())).collect();
        assert_eq!(leggi_alt(&modifica(&dopo, &[alt(altre.clone())]).unwrap(), NS_DC, "description").unwrap(), altre);
        assert!(modifica(&t, &[alt(vec![("it IT".into(), "x".into())])]).is_err());
        assert!(dopo.contains("<rdf:li xml:lang=\"it-IT\">Tramonto</rdf:li>"), "{dopo}");
        assert!(dopo.contains("<rdf:li xml:lang=\"x-default\">Sunset</rdf:li>"), "{dopo}");
    }

    #[test]
    fn namespace_dichiarato_sull_elemento_si_aggiorna() {
        let t = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\">\n   <dc:subject xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><rdf:Bag><rdf:li>vecchia</rdf:li></rdf:Bag></dc:subject>\n   <xmp:Rating xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">3</xmp:Rating>\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n";
        let c = [
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["nuova".into()])) },
            Campo { ns: NS_XMP, prefisso: "xmp", nome: "Rating", valore: Some(Valore::Testo("5".into())) },
        ];
        let dopo = modifica(t, &c).unwrap();
        assert_eq!(leggi_lista(&dopo, NS_DC, "subject").unwrap(), ["nuova"]);
        assert_eq!(leggi_testo(&dopo, NS_XMP, "Rating").unwrap().as_deref(), Some("5"));
        // anche con rdf dichiarato solo sull'elemento
        let t = t.replace(" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Desc", ">\n  <rdf:Desc").replace("<rdf:RDF>", "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">");
        assert_eq!(leggi_lista(&modifica(&t, &c[..1]).unwrap(), NS_DC, "subject").unwrap(), ["nuova"]);
    }

    #[test]
    fn valore_gia_nel_file_con_ritorno_a_capo_non_blocca_il_campo() {
        let t = con_accenti().replace("caffè &amp; città", "riga1&#13;riga2");
        let esistenti = leggi_lista(&t, NS_DC, "subject").unwrap();
        assert_eq!(esistenti[0], "riga1\rriga2");
        let c = Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(unisci(&esistenti, &[], &["nuova".to_string()]))) };
        let dopo = modifica(&t, &[c]).unwrap();
        assert_eq!(leggi_lista(&dopo, NS_DC, "subject").unwrap()[0], "riga1\rriga2");
        assert!(leggi_lista(&dopo, NS_DC, "subject").unwrap().contains(&"nuova".to_string()));
    }

    #[test]
    fn nome_lungo_non_impedisce_creare_e_aggiornare() {
        let dir = cartella("lungo");
        // sidecar di 254 byte: legale (limite 255), il temporaneo non deve allungare il nome
        let foto = foto_in(&dir, &format!("{}.jpg", "a".repeat(246)));
        assert_eq!(aggiorna(&foto, &campi()).unwrap(), Aggiornamento::Creato);
        let nuovo = [Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(vec!["solo".into()])) }];
        assert_eq!(aggiorna(&foto, &nuovo).unwrap(), Aggiornamento::Aggiornato);
        assert_eq!(file_in(&dir), 2, "niente temporanei rimasti");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn aggiorna_tiene_gli_attributi_estesi() {
        use std::process::Command;
        let dir = cartella("xattr");
        let foto = foto_in(&dir, "a.jpg");
        let p = percorso(&foto);
        std::fs::write(&p, darktable()).unwrap();
        assert!(Command::new("xattr").args(["-w", "user.test", "valore", p.to_str().unwrap()]).status().unwrap().success());
        assert_eq!(aggiorna(&foto, &campi()).unwrap(), Aggiornamento::Aggiornato);
        let letto = Command::new("xattr").args(["-p", "user.test", p.to_str().unwrap()]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&letto.stdout).trim(), "valore", "xattr persi");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
