//! I modelli del server: SigLIP come lo pubblica onnx-community, col testo (serve a `/testo`), più gli specialisti dell'app.
use nucleo::modelli::Modello;

macro_rules! siglip {
    ($percorso:literal, $file:literal, $sha:literal, $byte:literal) => {
        Modello {
            file: $file,
            url: concat!("https://huggingface.co/onnx-community/siglip2-base-patch16-384-ONNX/resolve/99f5d40afb5331b81eecee4bb02c360fbb9cdf8a/", $percorso),
            sha: $sha,
            byte: $byte,
            nome: $file,
            riconosce: "",
            licenza: "Apache 2.0",
        }
    };
}

pub const SIGLIP: [Modello; 3] = [
    siglip!("onnx/vision_model.onnx", "vision_model.onnx", "49ae4958b1098ca995e929d646f7be05a69c65e6344beae07d58c6598ffc5210", 372_975_112),
    siglip!("onnx/text_model.onnx", "text_model.onnx", "d28c21c7f12c38b0ec43aacb7ce2228fba6bd6b20641802ef2b29809ece46af8", 1_129_469_657),
    siglip!("tokenizer.json", "tokenizer.json", "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322", 34_363_039),
];
