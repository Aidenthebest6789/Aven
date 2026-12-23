# Aven v0.1.0 — development starter

Windows-first Tauri 2 / Rust / TypeScript desktop AI client. No dedicated backend required.

## Start on Windows
Install Node.js 22, Rust stable MSVC, Visual Studio Build Tools (Desktop development with C++), WebView2 and optionally Ollama. Open this folder in VS Code. Run:

```powershell
npm install
npm run tauri dev
```

For local inference install Ollama separately, run `ollama pull qwen2.5-coder:7b` (choose a smaller model if RAM is limited), and ensure Ollama is running. Default endpoint is `http://localhost:11434/v1`. For cloud providers disable local-only mode and configure an OpenAI-compatible endpoint, model and key. Native Anthropic/Gemini APIs are not implemented. Cloud providers may charge. Use a distinct provider ID for each credential. Keys use Windows credential storage. Never enter a key for an untrusted endpoint.

## Implemented starter code
- Chat UI, current conversation persisted locally, manual preferences with opt-in use.
- OpenAI-compatible non-streaming chat, including Ollama and compatible vision models.
- Text attachments, supported image attachments and bounded ZIP text inspection without extracting or modifying originals. ZIP analysis is partial; some entries are skipped. Attachments may contain secrets despite basic filtering; inspect before sending. Image bytes are not persisted in history.
- Actual activity messages, manual GitHub latest-release lookup.
- GitHub Windows build, Dependabot and manually triggered draft release workflows.
- Tauri NSIS packaging and separate Inno Setup installer starter. Inno installer requires WebView2 already installed; do not distribute it until dependency handling is added.

## Build
`npm run tauri build` produces a standard NSIS installer. For the optional Inno Setup prototype, install Inno Setup 6 and compile `installer/Aven.iss` after building. The Inno prototype is not the custom visual design from the plan.

## GitHub
Create your repository, push this folder, enable Actions, and enter owner/repo in Settings. The release workflow creates a draft after building; review it before publishing. The app only checks the latest release manually; it does not install updates. Signing, background checks, rollback and automatic release installation are future work.

## Not yet implemented
Streaming, multiple conversation history, automatic learning, SQLite, internet search/browsing, coding agent, safe terminal sandbox, project edits/checkpoints, PDF/Office parsing, backend, native provider adapters, automatic updates, full custom installer UI, tests and performance controls. No claim of production readiness. Current chat history and preferences use WebView localStorage, not encrypted storage. No automatic upload except explicit model requests; cloud requests require confirmation. Local-only mode is a UI guard, not an OS network sandbox. Avoid untrusted projects and sensitive data.

## Verification
Generated as source starter. Windows compilation and runtime have not been verified in the generation environment. Review dependency versions and run CI before distributing.
