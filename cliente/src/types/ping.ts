export interface PingResponse {
  estado: string;
  mensaje: string;
  version: string;
  timestamp: string;
  latencia_ms?: number;
}
