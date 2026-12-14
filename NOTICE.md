# NOTICE — Lightning V11

## 1. Aplikacja Lightning
**Lightning** *(wcześniej Błyskawica / SPARKLE)*  
Copyright (c) 2026 Andrzej Mątewski (V1B3hR / VIBER)  
Udostępniana na licencji **MIT** — pełny tekst znajduje się w pliku `LICENSE`.

## 2. Dołączony lokalny model AI (Qwen 2.5 Coder)
Jeśli dystrybucja zawiera plik modelu `model/qwen2.5-coder-7b-instruct-q4_k_m.gguf` oraz `model/tokenizer.json` (lub inny wariant z rodziny Qwen 2.5 Coder):

* **Model:** Qwen2.5-Coder (Alibaba Cloud / Qwen Team)
* **Licencja:** Apache License, Version 2.0
* **Źródło licencji:** https://www.apache.org/licenses/LICENSE-2.0

Zgodnie z warunkami licencji Apache 2.0 model jest udostępniany w stanie „AS IS” (tak jak jest), bez jakichkolwiek gwarancji, z zachowaniem niniejszej noty o autorstwie oraz licencji.

## 3. Biblioteki Open Source stron trzecich
Aplikacja Lightning korzysta z otwartoźródłowych bibliotek Rust (m.in. Tauri v2, Hugging Face Candle, Tokio, Serde, HNSW) oraz JavaScript/Vite, udostępnianych głównie na licencjach MIT i Apache 2.0. Pełny, wygenerowany wykaz pakietów i ich wersji znajduje się w pliku `THIRD_PARTY_LICENSES.txt`.

## 4. Opcjonalni Goście AI (BYOK — Bring Your Own Key)
Integracje opcjonalne z zewnętrznymi modelami (Google Gemini, OpenAI, Anthropic Claude, DeepSeek) są domyślnie wyłączone i wymagają jawnej zgody użytkownika oraz jego własnego klucza API. Korzystanie z tych usług podlega regulaminom i politykom prywatności odpowiednich dostawców.
