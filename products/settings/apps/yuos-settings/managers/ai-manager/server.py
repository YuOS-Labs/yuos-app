from yuos_sdk.mcp import App

from main import models, providers, set_model, status


app = App.from_manifest()


@app.tool("ai-manager.status")
def ai_status(modality: str | None = None) -> dict:
    return status(modality)


@app.tool("ai-manager.providers")
def ai_providers(modality: str) -> dict:
    return providers(modality)


@app.tool("ai-manager.models")
def ai_models(provider: str) -> dict:
    return models(provider)


@app.tool("ai-manager.set")
def ai_set(modality: str, provider: str, model: str) -> dict:
    return set_model(modality, provider, model)


if __name__ == "__main__":
    app.serve()
