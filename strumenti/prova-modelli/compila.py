"""Scarica i sorgenti di llama.cpp e il codice di ScoreLens alle versioni provate e compila llama.cpp per AVX2."""
import io, os, shutil, subprocess as s, sys, tarfile, urllib.request
def sorgente(repo, rev, dove):
    b = urllib.request.urlopen(f'https://codeload.github.com/{repo}/tar.gz/{rev}', timeout=300).read()
    with tarfile.open(fileobj=io.BytesIO(b)) as t: t.extractall('/w/tmp/src', filter='data')
    shutil.rmtree(dove, ignore_errors=True); shutil.move(f'/w/tmp/src/{repo.split("/")[1]}-{rev}', dove)
sorgente('Ray2627/ScoreLens', 'd2244187d26ed0855c79f815e53618690137d541', '/w/m/ScoreLens')
sorgente('ggml-org/llama.cpp', '333ab2e26dcde7a169f85dade54aa1de3845265d', '/w/llama')
D = {'CMAKE_BUILD_TYPE': 'Release', 'BUILD_SHARED_LIBS': 'OFF', 'GGML_NATIVE': 'OFF', 'GGML_AVX': 'ON', 'GGML_AVX2': 'ON', 'GGML_FMA': 'ON', 'GGML_F16C': 'ON', 'GGML_BMI2': 'ON',
     'GGML_AVX512': 'OFF', 'GGML_OPENMP': 'OFF', 'LLAMA_CURL': 'OFF', 'LLAMA_OPENSSL': 'OFF', 'LLAMA_BUILD_UI': 'OFF', 'LLAMA_BUILD_TESTS': 'OFF'}
c = os.path.dirname(sys.executable) + '/cmake'
s.run([c, '-S', '/w/llama', '-B', '/w/llama/b', *[f'-D{k}={v}' for k, v in D.items()]], check=True)
s.run([c, '--build', '/w/llama/b', '-j', os.environ['FILI'], '--target', 'llama-server', 'llama-quantize'], check=True)
shutil.copy('/w/llama/b/bin/llama-server', '/w/m/'); shutil.copy('/w/llama/b/bin/llama-quantize', '/w/llama/')
shutil.rmtree('/w/llama/b')
