use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub packaged: bool,
    pub ffmpeg: PathBuf,
    pub root: PathBuf,
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub whisper_model: PathBuf,
    pub diar_seg: PathBuf,
    pub diar_emb: PathBuf,
    pub ollama_url: String,
    pub ollama_model: String,
    pub llm_enabled: bool,
    pub threads: i32,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Self {
        let packaged = std::env::var_os("TRANSCRIPX_PACKAGED").is_some();
        let root = if let Ok(r) = std::env::var("TRANSCRIPX_ROOT") {
            PathBuf::from(r)
        } else {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            if cwd.join("web").join("index.html").exists() {
                cwd
            } else if let Some(parent) = cwd.parent() {
                if parent.join("web").join("index.html").exists() {
                    parent.to_path_buf()
                } else {
                    cwd
                }
            } else {
                cwd
            }
        };

        let data_dir = std::env::var("TRANSCRIPX_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| root.join("data"));
        let models_dir = std::env::var("TRANSCRIPX_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|_| root.join("models"));

        let whisper_model = std::env::var("TRANSCRIPX_WHISPER_MODEL")
            .map(PathBuf::from)
            .unwrap_or_else(|_| models_dir.join("whisper").join("ggml-large-v3-turbo-q5_0.bin"));

        let diar_seg = models_dir
            .join("diarization")
            .join("sherpa-onnx-pyannote-segmentation-3-0")
            .join("model.onnx");
        let diar_emb = models_dir
            .join("diarization")
            .join("nemo_en_titanet_small.onnx");

        let ollama_url = std::env::var("OLLAMA_URL").unwrap_or_else(|_| "http://127.0.0.1:11434".into());
        let ollama_model = std::env::var("TRANSCRIPX_LLM")
            .unwrap_or_else(|_| "qwen3:4b-instruct-2507-q4_K_M".into());
        let llm_enabled = std::env::var("TRANSCRIPX_LLM_ENABLED").map(|v| v != "0").unwrap_or(!packaged);

        let threads = std::env::var("TRANSCRIPX_THREADS")
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map(|n| n.get() as i32)
                    .unwrap_or(4)
                    .min(8)
            });

        let port = std::env::var("TRANSCRIPX_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8765);

        Self {
            packaged,
            ffmpeg: if packaged { root.join("ffmpeg.exe") } else { "ffmpeg".into() },
            root,
            data_dir,
            models_dir,
            whisper_model,
            diar_seg,
            diar_emb,
            ollama_url,
            ollama_model,
            llm_enabled,
            threads,
            port,
        }
    }

    pub fn audio_dir(&self) -> PathBuf {
        self.data_dir.join("audio")
    }

    pub fn upload_dir(&self) -> PathBuf {
        self.data_dir.join("uploads")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("transcripx.db")
    }

    pub fn diarization_ready(&self) -> bool {
        self.diar_seg.exists() && self.diar_emb.exists()
    }

    pub fn whisper_ready(&self) -> bool {
        self.whisper_model.exists()
    }
}
