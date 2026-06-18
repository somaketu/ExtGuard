from fastapi import APIRouter, Depends, HTTPException
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy import select
from pydantic import BaseModel
from typing import List
from app.core.database import get_db
from app.models.tenant import Endpoint
import uuid

router = APIRouter()

class ExtensionPayload(BaseModel):
    extension_id: str
    name: str
    version: str
    manifest_version: int

class AgentInventoryPayload(BaseModel):
    hostname: str
    os_type: str
    extensions: List[ExtensionPayload]

@router.post("/inventory")
async def receive_inventory(payload: AgentInventoryPayload, db: AsyncSession = Depends(get_db)):
    # For MVP, we will hardcode a tenant_id. Later, this will come from the agent's API key.
    mock_tenant_id = uuid.UUID("00000000-0000-0000-0000-000000000000")
    
    # Ensure the tenant exists (run this once in your DB: 
    # INSERT INTO tenants (id, name, slug) VALUES ('00000000-0000-0000-0000-000000000000', 'Default', 'default');
    # Actually, let's just create the endpoint if it doesn't exist for now.
    
    stmt = select(Endpoint).where(Endpoint.hostname == payload.hostname)
    result = await db.execute(stmt)
    endpoint = result.scalar_one_or_none()
    
    if not endpoint:
        endpoint = Endpoint(
            tenant_id=mock_tenant_id,
            hostname=payload.hostname,
            os_type=payload.os_type
        )
        db.add(endpoint)
        await db.flush()  # Get the ID without committing yet
    
    print(f"Received {len(payload.extensions)} extensions for endpoint {endpoint.hostname}")
    
    # TODO: Save the actual extensions to the extensions table next.
    
    await db.commit()
    return {"status": "success", "endpoint_id": str(endpoint.id), "received_count": len(payload.extensions)}
