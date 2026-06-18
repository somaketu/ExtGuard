from fastapi import FastAPI
from app.core.database import engine, Base
from app.models import tenant
from app.api.v1 import agent

app = FastAPI(
    title="ExtGuard API",
    description="Browser Extension Threat Analysis Platform",
    version="0.1.0"
)

app.include_router(agent.router, prefix="/api/v1/agent", tags=["Agent"])

@app.on_event("startup")
async def startup():
    async with engine.begin() as conn:
        await conn.run_sync(Base.metadata.create_all)

@app.get("/health")
async def health_check():
    return {"status": "healthy", "service": "ExtGuard Core API"}
