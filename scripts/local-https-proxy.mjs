#!/usr/bin/env node
/**
 * Reverse proxy HTTPS → app HTTP (bukti staging lokal).
 *   node scripts/local-https-proxy.mjs
 * Env: HTTPS_PORT (3443), TARGET (http://127.0.0.1:3500), CERT_DIR (backups/certs)
 */
import fs from "fs";
import https from "https";
import http from "http";
import path from "path";
import { fileURLToPath } from "url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, "..");
const certDir = process.env.CERT_DIR || path.join(root, "backups", "certs");
const port = Number(process.env.HTTPS_PORT || 3443);
const target = new URL(process.env.TARGET || "http://127.0.0.1:3500");

const key = fs.readFileSync(path.join(certDir, "key.pem"));
const cert = fs.readFileSync(path.join(certDir, "cert.pem"));

const server = https.createServer({ key, cert }, (req, res) => {
  const opts = {
    hostname: target.hostname,
    port: target.port,
    path: req.url,
    method: req.method,
    headers: {
      ...req.headers,
      host: target.host,
      "x-forwarded-proto": "https",
      "x-forwarded-host": req.headers.host || `127.0.0.1:${port}`,
    },
  };
  const p = http.request(opts, (up) => {
    res.writeHead(up.statusCode || 502, up.headers);
    up.pipe(res);
  });
  p.on("error", (e) => {
    res.writeHead(502, { "content-type": "text/plain" });
    res.end(`proxy error: ${e.message}`);
  });
  req.pipe(p);
});

server.listen(port, "127.0.0.1", () => {
  console.log(`HTTPS proxy https://127.0.0.1:${port} → ${target.origin}`);
});
