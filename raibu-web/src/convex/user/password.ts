import { decodeHex, encodeHexLowerCase } from '@oslojs/encoding';
import { constantTimeEqual } from '@oslojs/crypto/subtle';

import { syncScrypt } from 'scrypt-js';

const generateScryptKey = (data: string, salt: string, blockSize = 16) => {
	const encodedData = new TextEncoder().encode(data);
	const encodedSalt = new TextEncoder().encode(salt);

	const keyUint8Array = syncScrypt(encodedData, encodedSalt, 16384, blockSize, 1, 64);

	return new Uint8Array(keyUint8Array);
};

export const hash = (password: string) => {
	const salt = encodeHexLowerCase(crypto.getRandomValues(new Uint8Array(16)));
	const key = generateScryptKey(password.normalize('NFKC'), salt);

	return `${salt}:${encodeHexLowerCase(key)}`;
};

export const verify = (hash: string, password: string) => {
	const parts = hash.split(':');
	if (parts.length !== 2) return false;
	const [salt, key] = parts;

	const targetKey = generateScryptKey(password.normalize('NFKC'), salt);

	return constantTimeEqual(targetKey, decodeHex(key));
};
