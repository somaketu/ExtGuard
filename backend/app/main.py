# app/main.py
from fastapi import FastAPI
from app.core.database import engine, Base

app = FastAPI(
    title="ExtGuard API",
    description="Browser Extension Threat Analysis Platform",
    version="0.1.0"
)

@app.on_event("startup")
async def startup():
    # Create tables (For dev only. We will use Alembic for migrations later)
    async with engine.begin() as conn:
        await conn.run_sync(Base.metadata.create_all)

@app.get("/health")
async def health_check():
    return {"status": "healthy", "service": "ExtGuard Core API"}