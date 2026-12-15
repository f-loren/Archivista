# Tagliando 2026-12-14

Controllo di regole, specifica e decisioni (D106-D121) secondo la skill manutenzione-progetto. Applicato in questo giro solo il riordino delle consegne (log in `docs/log-consegne.md`) e tre righe nel blocco «Progetto» del CLAUDE.md. Tutto il resto qui sotto è **proposta**: si applica dopo il sì dell'autore.

**Esito (15/12):** l'autore ha risposto «tutte». Applicate P1-P20 (colonna «Esito» qui sotto); P21 applicata come «lasciarli»: nessun ramo cancellato né inviato, la copia di lavoro `Archivista-notte-2026-12-14` resta finché l'autore non dice di toglierla.

## Misure

- Consumi: non misurati in questo giro (nessun `/context` né `ccusage` da qui).
- CLAUDE.md 1,9 mila caratteri (budget 4 mila): bene. Blocco «Progetto» 8 righe (budget 6).
- TODO.md: una consegna di 12 righe (budget 30): bene.
- docs/INTENZIONI.md 48 mila caratteri, docs/SPEC.md 41 mila: oltre la soglia di 20 mila, vedi P18.
- docs/log-modelli.md: nessuna scalata ripetuta nella stessa area.
- Segnalazioni sulle skill per questo progetto: nessuna.
- Percorsi citati nel blocco «Progetto»: esistono tutti.
- Prova a freddo: con il CLAUDE.md e TODO.md si sa dove si è e il passo dopo (codice di D118). Passata.

## SPEC.md contro le decisioni

| N | Cosa | Perché | Effetto | Esito |
|---|---|---|---|---|
| P1 | §6 «Con che cosa»: riscrivere senza Vision. Specialisti in ONNX: SigLIP 2 base 384, Places365 (interno, esterno), rilevatore di oggetti (albero, fiore), YuNet per i volti, D-FINE crowd per le persone, saturazione per il bianco e nero. Le scritte (regole `testo`): dire con che cosa si leggono o toglierle dalla v0.1 | D109 toglie Vision, D120 vuole `scena` e `oggetti` anche sul Mac; oggi il paragrafo descrive Vision, macOS 15 e le foto «di servizio» di Vision | chi scrive il codice del riconoscimento non segue più una SPEC superata | applicata (15/12) |
| P2 | §6 «Prima del codice, una prova»: spostare i risultati con Vision in una riga di storia con rimando a `prova-D100/rapporto.md`, e scrivere la prova che resta: le 200 foto senza Vision (D109) | i numeri citati (F1 0,913, persone di spalle trovate da Vision) valgono per una via abbandonata | si sa quale prova manca prima del codice | applicata (15/12) |
| P3 | §6 «Licenze dei modelli»: allinearla a D111 (l'app scarica i modelli al primo avvio con nome e licenza; ammesse anche AGPL/GPL; i non commerciali con l'avviso «solo per ricerca»); togliere le frasi su Vision e Foundation Models | oggi esclude l'AGPL che D111 ammette e che §6 bis usa (YOLOv8s Open Images) | SPEC e decisioni dicono la stessa regola | applicata (15/12) |
| P4 | §6 bis: togliere il tipo di regola `vision` o segnarlo come ignorato; «questi due solo sul server» → anche sul Mac (D120); «sul Mac volti e persone vengono da Vision» → YuNet e D-FINE ovunque; «fuori dal codice Swift» → «fuori dal codice»; le parole di partenza restano quelle già nel dizionario, senza dire che le accende Vision | D109, D120, D107 | il dizionario e l'interprete hanno una sola descrizione per tutti i sistemi | applicata (15/12) |
| P5 | §6 bis «Segnali interni»: «all'aperto» viene da Places365 (`scena`), non dalla classe `outdoor` di Vision | D109 | coerente con P4 | applicata (15/12) |
| P6 | §6 «Dove si scrivono»: aggiungere D121 (parole sia in `dc:subject` sia in `lr:hierarchicalSubject`, anche le parole del riconoscimento senza famiglia) | D121 precisa D99; oggi lo dice solo §6 bis «Famiglie» | chi scrive il sidecar trova la regola dove la cerca | applicata (15/12) |
| P7 | §8 Architettura: sostituire lo schema SwiftUI / ArchivistaCore / MLX con Rust e Tauri 2 (`nucleo` per la parte che lavora, schermate HTML); il Tagger fuori dalla v0.1 | D107, D108, D109 | lo schema descrive il codice che c'è | applicata (15/12) |
| P8 | §7 Dati: cartella dati per sistema (quella di Tauri, oggi `org.archivista.tappa0`), non solo `~/Library/Application Support` | D106 | vale anche per Windows e Linux | applicata (15/12) |
| P9 | §1 «da solo sul suo Mac», §2.9 «si comporta come un'app Mac», §3 e §4.5 «Mostra nel Finder», criterio 19 «lingua di prova di Xcode»: parole valide sui tre sistemi (es. «Mostra nella cartella», scorciatoie ⌘/Ctrl) | D106 | nessuna regola d'interfaccia scritta solo per il Mac | applicata (15/12) |
| P10 | §9 criterio 13: la misura del 9/12 era con Vision; scrivere che va rifatta senza Vision (D109) | il criterio risulta già soddisfatto con una via che non c'è più | il criterio torna aperto finché la prova nuova non passa | applicata (15/12) |
| P11 | §9 v0.3: nome e repository sono fatti (D117); la distribuzione è già un .dmg nella Release di GitHub, contro D56 «niente DMG» e l'Aperta 12 | D117 e la v0.0.1 pubblicata | va presa una decisione sulla distribuzione (firma, notarizzazione) | applicata (15/12) |
| P12 | §10 Aperte: togliere l'elenco storico D99-D104 «scritte col sì alla SPEC» e lasciare solo le aperte vere (12, 13, 14) con rimando | il registro è la tabella Decisioni; l'elenco è una copia | §10 più corta, un posto per ogni informazione | applicata (15/12) |
| P13 | Introduzione: cita `DESIGN.md`, che nel repository non c'è | rimando rotto | crearlo dai mockup o togliere il rimando | applicata (15/12) |

## INTENZIONI.md

| N | Cosa | Perché | Effetto | Esito |
|---|---|---|---|---|
| P14 | «In una frase» e «Destinazione» parlano ancora di FotoTag, del Mac e della beta v0.2 da compilare senza DMG: riscriverli per Archivista (tre sistemi, v0.1 della SPEC §9) | D97, D106, D117 | chi legge le intenzioni trova il progetto di oggi | applicata (15/12) |
| P15 | «Fuori perimetro»: togliere «Altri sistemi operativi» (contro D106); rivedere «fino alla v0.2: firma, notarizzazione, distribuzione pubblica» dopo la v0.0.1 su GitHub | D106, D117 | niente contraddizioni dentro il file | applicata (15/12) |
| P16 | Aperte 5, 8, 9 e 10 nascono da FotoTag (modello di Qwen, disco in cloud, regole implicite del codice Swift, soglia SigLIP): dire per ognuna se vale ancora per Archivista o chiuderla; Aperta 13 è risolta in parte da D109 | D107: il codice Swift è solo riferimento | elenco delle aperte affidabile | applicata (15/12) |
| P17 | «Nebbia»: rivedere le righe legate al Mac e a Qwen (sandbox, Ollama, Gemma, processo separato per la GPU) dopo D106 e D109 | superate in parte | idem | applicata (15/12) |
| P18 | File oltre 40 mila caratteri: spostare le decisioni dell'era FotoTag (fino a D96 circa) in `docs/archivio/decisioni-fototag.md` con un rimando, lasciando nella tabella le decisioni di Archivista (D97 in poi) | ogni sessione che legge le decisioni paga il file intero | letture più corte; i rimandi «D42» restano validi col file d'archivio. Da fare con il riordino sicuro (cercare chi cita i numeri) | applicata (15/12) |

## CLAUDE.md e pulizia

| N | Cosa | Perché | Effetto | Esito |
|---|---|---|---|---|
| P19 | Blocco «Progetto» da 8 a 6 righe: unire la riga di build e ONNX a «Stack», la riga «Versione» a «Repository» | budget del blocco | stesso contenuto, meno righe | applicata (15/12) |
| P20 | «Ultimo audit: mai»: un audit del codice prima della v0.1 | regola della skill programmare | rischio più basso al rilascio | applicata (15/12) |
| P21 | Rami locali: `notte/2026-12-14` è unito in `main` (si può togliere con la sua copia di lavoro quando l'autore lo dice); `master` e `notte/2026-12-09/10/13` sono storia privata: lasciarli o conservarli come tag locali | pulizia | `git branch` più leggibile, niente si perde | lasciati (15/12) |
