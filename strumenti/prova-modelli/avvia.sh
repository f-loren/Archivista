#!/bin/bash
# Prova dei modelli di Archivista. Uso: ./avvia.sh prova3     solo 3 foto, coi modelli leggeri per l'emozione
#                                       ./avvia.sh emozione   i modelli per l'emozione, tutte le foto
#                                       ./avvia.sh            tutti i modelli, tutte le foto
#                                       ./avvia.sh ogni-giorno emozione    riprende da solo ogni giorno, finché ha finito (cron)
#                                       ./avvia.sh pulisci    toglie ciò che questo script ha creato, tranne out/
# Se si ferma, lo stesso comando riprende dall'ultima foto finita.
set -uo pipefail
cd "$(dirname "$(readlink -f "$0")")"; Q=$PWD
IMG=python:3.12-slim-trixie COMP=python:3.12-trixie NOME=archivista-prova-modelli
RAM=${RAM:-10g} CPU=${CPU:-3} LIBERI=${LIBERI:-10}   # GB sempre liberi sul disco
dico(){ echo "$(TZ=Europe/Rome date +%H:%M) $*" | tee -a out/diario.txt; }
basta(){ dico "$*"; exit "${ESCE:-1}"; }
mkdir -p out out3 m tmp foto3
SEGNO="# archivista-prova-modelli"
togli_cron(){ command -v crontab >/dev/null && crontab -l 2>/dev/null | grep -qF "$SEGNO" && { crontab -l | grep -vF "$SEGNO" | crontab -; }; }
if [ "${1:-}" = ogni-giorno ]; then
  case ${2:-} in emozione|tutto) ;; *) basta "Uso: ./avvia.sh ogni-giorno emozione (oppure tutto)";; esac
  command -v crontab >/dev/null || basta "Qui non c'è cron: rilanciare a mano ogni giorno"
  # ogni mezz'ora ci prova: se sta già lavorando o è fuori orario non fa niente. Così riparte anche se la macchina si accende tardi
  { crontab -l 2>/dev/null | grep -vF "$SEGNO"; echo "5,35 * * * * cd '$Q' && ./avvia.sh $2 >/dev/null 2>&1 $SEGNO"; } | crontab - && dico "Ripresa automatica accesa: si toglie da sola alla fine, o con ./avvia.sh pulisci"; exit
fi
if [ "${1:-}" != pulisci ]; then exec 9>tmp/lucchetto; flock -n 9 || { echo "Sta già lavorando"; exit 0; }; fi

# Dalle 9:05; nessuna foto nuova dopo le 22:30, tutto chiuso entro le 22:40. Fermo il 1° gennaio dalle 10.
oggi=$(TZ=Europe/Rome date +%F); s(){ TZ=Europe/Rome date -d "$oggi $1" +%s; }
if [ -z "${SENZA_ORARIO:-}" ]; then
  INIZIO=$(s 09:05) FINE=$(s 22:30) CHIUDI=$(s 22:39)
  case $oggi in *-01-01) FINE=$(s 09:45) CHIUDI=$(s 09:54);; esac
else INIZIO=0 FINE=$(( $(date +%s) + 86400 )); CHIUDI=$((FINE + 900)); fi
orario(){ local n; n=$(date +%s); [ "$n" -ge "$INIZIO" ] && [ "$n" -lt "$FINE" ] || { echo "Fuori orario: si lavora dalle 9:05"; exit 75; }; }

dentro(){ # dentro <none|bridge> <comando...>: un contenitore usa e getta, nessuna porta, foto in sola lettura
  local rete=$1; shift; orario
  timeout -k 20 $((CHIUDI - $(date +%s))) docker run --rm --init --name $NOME --network "$rete" \
    --memory "$RAM" --memory-swap "$RAM" --cpus "$CPU" --cpu-shares 128 --pids-limit 512 --oom-score-adj 900 \
    --cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp:size=256m --user "$(id -u):$(id -g)" \
    -e HOME=/w/tmp -e TMPDIR=/w/tmp -e HF_HOME=/w/tmp/hf -e TORCH_HOME=/w/tmp -e HF_HUB_DISABLE_TELEMETRY=1 -e PYTHONUNBUFFERED=1 -e PYTHONDONTWRITEBYTECODE=1 \
    -e FILI="$CPU" -e PAUSA=0.2 -e FINE="$FINE" -e LIMITE="${LIMITE:-120}" -e PENSIERO="${PENSIERO:-400}" -e MEGAPIXEL="${MEGAPIXEL:-0.5}" \
    -v "$Q:/w" -v "$Q/foto:/w/foto:ro" -w /w $IMG nice -n 19 "$@"
}
spazio(){ local l; l=$(df --output=avail -BG . | tail -1 | tr -dc 0-9); [ $((l - $1)) -ge "$LIBERI" ] || { dico "Spazio: servono $1 GB oltre ai $LIBERI da lasciare, liberi $l"; return 1; }; }
memoria(){ local g; g=$(awk '/MemAvailable/{print int($2/1048576)}' /proc/meminfo); [ "$g" -ge "$1" ] || { dico "Memoria: servono $1 GB disponibili, ce ne sono $g"; return 1; }; }

passo(){ # passo <foto> <uscita> <nome>: riprende da solo; una foto oltre il limite si salta, alla terza il modello si abbandona
  local n e LIMITE=${LIMITE:-120}; case $3 in scorelens|presonance*) LIMITE=300;; esac
  for n in 1 2 3 4 5; do
    [ -f "$2/$3.json" ] && return 0
    dentro none v/bin/python prova.py "$1" m "$2" "$3" 2>&1 | grep -v Warn | tee -a out/diario.txt; e=${PIPESTATUS[0]}
    case $e in 0) return 0;; 75|124|137) [ "$(date +%s)" -ge "$FINE" ] && ESCE=75 basta "$3 sospeso: si riprende da qui nel prossimo orario"; [ "$e" = 137 ] && { dico "$3: chiuso, probabilmente per memoria"; return 1; };;
      142) dico "$3: foto oltre ${LIMITE:-120} secondi, saltata";; *) dico "$3: errore $e"; return 1;; esac
  done; return 1
}
prepara(){
  [ -f m/pronti ] && return 0
  spazio 6 && memoria 4 || basta "Mi fermo qui"
  docker image inspect $IMG >/dev/null 2>&1 || { docker pull -q $IMG && touch immagine-nostra; } || basta "Immagine non scaricata"
  dico "Scarico l'ambiente"
  dentro bridge sh -c 'python -m venv v && v/bin/pip install -q --no-cache-dir -r requisiti.txt' || basta "Scaricamento non riuscito: rilanciare"
  dico "Compilo il programma per i modelli grandi"
  if [ ! -f llama/llama-quantize ]; then
    docker image inspect $COMP >/dev/null 2>&1 || { docker pull -q $COMP && touch compilatore-nostro; } || basta "Immagine non scaricata"
    IMG=$COMP dentro bridge v/bin/python compila.py > out/compilazione.txt 2>&1 || basta "Compilazione non riuscita, vedi out/compilazione.txt"
  fi
  [ -f compilatore-nostro ] && docker image rm $COMP >/dev/null && rm compilatore-nostro   # libera 1,6 GB per i grandi
  touch m/pronti
}
togli(){ rm -f "m/$1"*.gguf; }
finale(){ # finale <nome>: prima 3 foto, poi tutte, poi libera il disco; se non riesce i pesi restano, per capire e riprovare
  passo foto3 out3 "$1" && passo foto out "$1" && togli "$1"
}
grande(){ # grande <nome> <deposito> <GB di picco sul disco>: scarica e converte, comprime a 4 bit, prova, cancella
  [ -f "out/$1.json" ] && return 0
  local LIMITE=600
  memoria 9 || return 1
  if [ ! -f "m/$1.gguf" ]; then
    [ -f "m/$1-q8.gguf" ] || spazio "$3" || return 1
    rm -f "m/$1"*.tmp
    if [ ! -f "m/$1-q8.gguf" ]; then
      dico "$1: scarico e converto"; dentro bridge v/bin/python converti.py "$2" "m/$1-q8.gguf.tmp" >> out/conversione.txt 2>&1 && mv "m/$1-q8.gguf.tmp" "m/$1-q8.gguf" || { dico "$1: conversione non riuscita, vedi out/conversione.txt"; rm -f "m/$1"*.tmp; return 1; }
    fi
    rm -rf tmp/pesi; dico "$1: comprimo a 4 bit"; dentro none llama/llama-quantize --allow-requantize "m/$1-q8.gguf" "m/$1.gguf.tmp" Q4_K_M "$CPU" >> out/conversione.txt 2>&1 && mv "m/$1.gguf.tmp" "m/$1.gguf" && rm -f "m/$1-q8.gguf" || { dico "$1: compressione non riuscita"; return 1; }
  fi
  [ -f "m/$1-mmproj.gguf" ] || { dentro bridge v/bin/python converti.py "$2" "m/$1-mmproj.gguf.tmp" --mmproj >> out/conversione.txt 2>&1 && mv "m/$1-mmproj.gguf.tmp" "m/$1-mmproj.gguf"; } || { dico "$1: conversione non riuscita"; return 1; }
  rm -rf tmp/pesi
  [ "$1" = emobserver ] || { finale "$1"; return; }
  passo foto3 out3 emobserver && passo foto out emobserver || return 1
}
pronto(){ # pronto <nome> <GB>: modello grande già compresso, solo da scaricare
  [ -f "out/$1.json" ] && return 0
  local LIMITE=600
  memoria 9 || return 1
  [ -f "m/$1.gguf" ] && [ -f "m/$1-mmproj.gguf" ] || { spazio "$2" && dico "$1: scarico" && dentro bridge v/bin/python scarica.py "$1"; } || { dico "$1: scaricamento non riuscito"; return 1; }
  finale "$1"
}

trap 'docker stop -t 5 $NOME >/dev/null 2>&1; exit 130' INT TERM
case ${1:-tutto} in
pulisci)
  togli_cron; docker rm -f $NOME >/dev/null 2>&1; rm -rf v m tmp llama foto3 out3
  [ -f compilatore-nostro ] && docker image rm $COMP && rm compilatore-nostro
  [ -f immagine-nostra ] && docker image rm $IMG && rm immagine-nostra
  echo "Restano foto/, out/ e i file del pacchetto in $Q"; exit;;
esac
orario
[ -n "$(ls foto 2>/dev/null)" ] || basta "Manca la cartella foto/ con le copie"
[ -n "$(ls foto3)" ] || ls foto | head -3 | while read -r f; do cp "foto/$f" foto3/; done
prepara
COSA=${1:-tutto} EMOZIONE="emozione presonance1 presonance2 presonance3 presonance4"
case $COSA in prova3|emozione) LEGGERI=$EMOZIONE;; tutto) LEGGERI="estetica cinema ricordo profondita scorelens $EMOZIONE";; *) basta "Comando sconosciuto: $COSA";; esac
pagine(){ dentro none v/bin/python prova.py foto m out pagina > out/riassunto.json; }
mancano=$(for p in $LEGGERI; do [ -f out/$p.json ] || echo $p; done)
if [ -n "$mancano" ]; then
  spazio 8 || basta "Mi fermo qui"
  dico "Scarico i modelli leggeri"; dentro bridge v/bin/python scarica.py $mancano || basta "Scaricamento non riuscito: rilanciare"
  for p in $mancano; do passo foto3 out3 $p || dico "$p: non va, si salta"; done
fi
[ $COSA = prova3 ] && exit
for p in $mancano; do [ -f out3/$p.json ] && { passo foto out $p || dico "$p: incompleto"; }; done
pagine
if [ -z "$(for p in $LEGGERI; do [ -f out/$p.json ] || echo $p; done)" ]; then rm -rf m/cine m/depth m/aes m/sl m/siglip m/pres m/*.ok; fi   # libera disco per i grandi
pronto glm 9 || dico "glm: non completato"
grande emobserver wudq/EmObserver 14 || dico "emobserver: non completato"
if [ -f out/emobserver.json ] && [ ! -f out/emobserver_ragiona.json ]; then   # stessi pesi, ma prima ragiona: molto più lento
  pagine; LIMITE=2400; passo foto3 out3 emobserver_ragiona && passo foto out emobserver_ragiona || dico "emobserver_ragiona: non completato"; LIMITE=
fi
[ -f out/emobserver_ragiona.json ] && togli emobserver
if [ $COSA = tutto ]; then
  grande artimuse Thunderbolt215215/ArtiMuse 13 || dico "artimuse: non completato"
  grande qrealign q-future/Q-ReAlign-Pro-9B 15 || dico "qrealign: non completato"
fi
pagine
togli_cron
dico "Finito. Da guardare: out/emozioni.html$([ $COSA = tutto ] && echo " e out/prova.html")"
