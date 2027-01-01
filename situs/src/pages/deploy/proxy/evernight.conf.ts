import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

export function GET() {
  const profile = readFileSync(resolve(process.cwd(), '../deploy/proxy/evernight.conf'), 'utf8');
  return new Response(profile, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}
