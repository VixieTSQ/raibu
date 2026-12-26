/* eslint-disable @typescript-eslint/consistent-type-definitions */

import type { addressWithName } from '$lib/components/form/schemas';
import type z from 'zod/v4';
import '@types/cloudflare-turnstile';

declare global {
	namespace App {
		interface Error {
			message: string;
			// errorId?: string;
		}

		interface PageState {
			currentOpenModal?: string;
			loginDialogState?: 'login' | 'resetPassword';
			changeEmailDialogEmail?: string;
			checkoutSession?: string;
		}
	}
}

export { };
