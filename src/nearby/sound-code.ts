// Short, bounded packets for the sound alternative to the return QR. The offer fingerprint keeps
// another nearby game's reply out; the reply fingerprint checks the complete reassembled message.
import { MAX_CODE_LENGTH } from './signal.ts';

const MAGIC = [0x54, 0x33, 0x53, 1] as const;
const HEADER = 24;
const PART_BYTES = 96;
const MAX_PARTS = 8;
const ANSWER_PREFIX = 'T3B1.';

const fingerprint = async (bytes: Uint8Array<ArrayBuffer>) => new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)).slice(0, 8);
const same = (a: Uint8Array, b: Uint8Array) => a.length === b.length && a.every((byte, i) => byte === b[i]);

export async function soundPackets(offer: string, answer: string): Promise<Uint8Array<ArrayBuffer>[]> {
  if (answer.length > MAX_CODE_LENGTH || !answer.startsWith(ANSWER_PREFIX) || !/^[\w-]+$/.test(answer.slice(ANSWER_PREFIX.length))) {
    throw new Error('This is not a Wi-Fi reply code.');
  }
  const body = answer.slice(ANSWER_PREFIX.length).replaceAll('-', '+').replaceAll('_', '/');
  const bytes = Uint8Array.from(atob(body + '='.repeat((4 - body.length % 4) % 4)), (char) => char.charCodeAt(0));
  const count = Math.ceil(bytes.length / PART_BYTES);
  if (count < 1 || count > MAX_PARTS) throw new Error('This reply is too long for sound. Scan the reply instead.');
  const [offerId, replyId] = await Promise.all([fingerprint(new TextEncoder().encode(offer)), fingerprint(bytes)]);
  return Array.from({ length: count }, (_, index) => {
    const part = bytes.slice(index * PART_BYTES, (index + 1) * PART_BYTES);
    const packet = new Uint8Array(HEADER + part.length);
    packet.set(MAGIC);
    packet.set(offerId, 4);
    packet.set(replyId, 12);
    packet[20] = index;
    packet[21] = count;
    packet[22] = bytes.length >> 8;
    packet[23] = bytes.length & 255;
    packet.set(part, HEADER);
    return packet;
  });
}

export async function soundReply(offer: string, progress: (received: number, total: number) => void) {
  const offerId = await fingerprint(new TextEncoder().encode(offer));
  let replyId: Uint8Array | undefined;
  let length = 0;
  const parts = new Map<number, Uint8Array>();
  return async (packet: Uint8Array): Promise<string | undefined> => {
    if (packet.length <= HEADER || packet.length > HEADER + PART_BYTES || !MAGIC.every((byte, i) => packet[i] === byte) || !same(packet.subarray(4, 12), offerId)) return;
    const index = packet[20] ?? 0;
    const count = packet[21] ?? 0;
    const size = ((packet[22] ?? 0) << 8) | (packet[23] ?? 0);
    if (size < 1 || size > MAX_PARTS * PART_BYTES || count !== Math.ceil(size / PART_BYTES) || index >= count) return;
    if (packet.length - HEADER !== Math.min(PART_BYTES, size - index * PART_BYTES)) return;
    if (replyId === undefined) {
      replyId = packet.slice(12, 20);
      length = size;
    }
    if (length !== size || !same(replyId, packet.subarray(12, 20))) return;
    if (!parts.has(index)) {
      parts.set(index, packet.slice(HEADER));
      progress(parts.size, count);
    }
    if (parts.size !== count) return;
    const bytes = new Uint8Array(length);
    for (const [i, part] of parts) bytes.set(part, i * PART_BYTES);
    if (!same(await fingerprint(bytes), replyId)) {
      parts.clear();
      replyId = undefined;
      return;
    }
    return ANSWER_PREFIX + btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
  };
}
