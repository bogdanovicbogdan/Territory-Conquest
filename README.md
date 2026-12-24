# Territory Conquest
Real-time strateška igra osvajanja teritorija, zasnovana na Neo4j-u i Redis-u.

## Uputstvo za pokretanje

### 1. Docker
U korenu projekta pokrenuti:
```bash
docker compose up -d
```

### 2. Pokretanje Rust backend servera
U novom terminalu:
```bash
cd backend
cargo run
```

### 3. Pokretanje React frontenda
U posebnom terminalu:
```bash
cd frontend
npm install
npm run dev
```
Otvoriti `http://localhost:5173` (u 2 do 4 taba za simulaciju više igrača).

## Potrebne verzije
- **Docker & Docker Compose:** `>= 24.0` (`neo4j:5-community` sa APOC pluginom, `redis:7-alpine`)
- **Rust & Cargo:** `>= 1.85` (`edition = "2024"`)
- **Node.js & npm:** Node `^20.19.0` ili `>= 22.12.0`, npm `>= 10.0`
