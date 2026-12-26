import { convert } from 'html-to-text';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { Resend } from '@convex-dev/resend';
import { components, internal } from '../_generated/api';
import type { Doc, Id } from '../_generated/dataModel';
import {
	assert,
	generateToken,
	hourMilliseconds,
	minuteMilliseconds,
	randomReader
} from '../utils';
import { generateRandomString } from '@oslojs/crypto/random';
import ResetPasswordEmail from './_build/ResetPasswordEmail';
import TooManyLoginsEmail from './_build/TooManyLoginsEmail';
import PasswordResetAlert from './_build/PasswordResetAlert';
import VerifyEmail from './_build/VerifyEmail';
import { baseDatabaseMod, type RunMutationCtx, type SchedulerCtx, type WriterCtx } from '../dbUtils';
import { internalMutation } from '../_generated/server';
import { createArgs } from '../dbUtils/args';
import type { GeolocationWithSession, GeolocationWithoutSession } from '../../lib/geolocation';
import { countries } from 'country-data-list';
import { getEmail, getIsDev, getWebsiteUrl } from '../env';

export const resend: Resend = new Resend(components.resend, {
	testMode: false
});

const sendEmail = async (ctx: RunMutationCtx, recipient: string, subject: string, html: string) => {
	await resend.sendEmail(
		ctx,
		getIsDev() ?
			`onboarding@resend.dev` :
			`Raibu <${getEmail()}>`,
		recipient,
		subject,
		html,
		convert(html, {
			selectors: [
				{ selector: 'img', format: 'skip' },
				{ selector: '#__raibu-preview-text', format: 'skip' }
			]
		})
	);
};

export const sendEmailVerificationEmail = async (
	ctx: WriterCtx & RunMutationCtx & SchedulerCtx,
	options:
		| {
			type: 'verifyCurrentEmail';
			userId: Id<'users'>;
		}
		| {
			type: 'changeEmail';
			userId: Id<'users'>;
			to: string;
		}
) => {
	const user = await ctx.db.get(options.userId);
	assert(user !== null);

	const code = await (async () => {
		if (options.type === 'verifyCurrentEmail') {
			const existingCode = await ctx.db
				.query('emailVerificationCodes')
				.withIndex('by_user_and_type', (q) =>
					q
						.eq('userId', options.userId)
						.eq('data.type', 'new')
						.gte('_creationTime', Date.now() - minuteMilliseconds * 20)
				)
				.first();

			if (existingCode !== null) {
				return existingCode;
			}
		}

		const generatedCode = generateRandomString(randomReader, '0123456789', 6);

		const id = await ctx.db.insert('emailVerificationCodes', {
			userId: options.userId,
			code: generatedCode,
			data:
				options.type === 'verifyCurrentEmail'
					? {
						type: 'new'
					}
					: {
						type: 'replace',
						newEmail: options.to.toLowerCase()
					}
		});
		const expireFunctionId = await ctx.scheduler.runAfter(
			minuteMilliseconds * 30,
			internal.utilFunctions.deleteRow,
			{ rowId: id }
		);
		await ctx.db.patch(id, {
			expireFunction: expireFunctionId
		});

		const result = await ctx.db.get(id);
		assert(result !== null);

		return result;
	})();

	const html = renderTemplate(VerifyEmail, {
		verifyCode: code.code,
		type: options.type
	});
	await sendEmail(
		ctx,
		options.type === 'verifyCurrentEmail' ? user.email : options.to,
		'Your email verification code',
		html
	);
};

const getOrCreateAuthenticationToken = async (
	ctx: WriterCtx & RunMutationCtx & SchedulerCtx,
	userId: Id<'users'>,
	type: Doc<'authenticationTokens'>['type']
) => {
	const existingToken = await ctx.db
		.query('authenticationTokens')
		.withIndex('by_user_and_type', (q) =>
			q
				.eq('userId', userId)
				.eq('type', type)
				.gte('_creationTime', Date.now() - hourMilliseconds * 3)
		)
		.first();

	if (existingToken === null) {
		const token = generateToken();

		const id = await ctx.db.insert('authenticationTokens', {
			token,
			userId,
			type
		});
		const expireFunctionId = await ctx.scheduler.runAfter(
			hourMilliseconds * 4,
			internal.utilFunctions.deleteRow,
			{ rowId: id }
		);
		await ctx.db.patch(id, {
			expireFunction: expireFunctionId
		});

		return token;
	} else {
		return existingToken.token;
	}
};

export const sendPasswordResetRequestEmail = async (
	ctx: WriterCtx & RunMutationCtx & SchedulerCtx,
	userId: Id<'users'>
) => {
	const user = await ctx.db.get(userId);
	assert(user !== null);

	const token = await getOrCreateAuthenticationToken(ctx, userId, 'passwordReset');

	const html = renderTemplate(ResetPasswordEmail, {
		resetLink: `${getWebsiteUrl()}/?password-reset=${token}`
	});
	await sendEmail(ctx, user.email, 'Reset your password', html);
};

export const sendAccountLockNotificationEmail = async (
	ctx: WriterCtx & RunMutationCtx & SchedulerCtx,
	userId: Id<'users'>
) => {
	const user = await ctx.db.get(userId);
	assert(user !== null);

	const token = await getOrCreateAuthenticationToken(ctx, userId, 'accountLocked');

	const html = renderTemplate(TooManyLoginsEmail, {
		unlockLink: `${getWebsiteUrl()}/user/unlock/${token}`
	});
	await sendEmail(ctx, user.email, 'Unlock your account', html);
};
export const sendPasswordResetAlertEmail = async (
	ctx: WriterCtx & RunMutationCtx,
	userId: Id<'users'>,
	geolocation: GeolocationWithSession | GeolocationWithoutSession
) => {
	const user = await ctx.db.get(userId);
	assert(user !== null);

	const country = countries[geolocation.countryCode.toUpperCase() as keyof typeof countries] as unknown as (typeof countries)[keyof typeof countries][number];

	const city = geolocation.city.split(" ")
		.map((word) => word === "" ? "" : `${word[0].toUpperCase()}${word.slice(1)}`)
		.join(" ");
	const location = `${country.name} ${country.emoji}, ${city} ${geolocation.regionCode.toUpperCase()}`;

	const html = renderTemplate(PasswordResetAlert, {
		location
	});
	await sendEmail(ctx, user.email, 'Raibu password changed', html);
};

const renderTemplate = <Props extends Record<string, unknown>>(
	component: Component<Props>,
	props: Props
) => {
	const html = render(component, { props }).body;

	return html.replaceAll(/class="s-[\w-]+"/g, '').replaceAll(/data-svelte-h="[\w-]+"/g, '');
};

export const cleanupResend = internalMutation(
	baseDatabaseMod(
		createArgs({}),
		async (ctx) => {
			await Promise.all([
				ctx.runMutation(
					components.resend.lib.cleanupOldEmails,
					{}
				),
				ctx.runMutation(
					components.resend.lib.cleanupAbandonedEmails,
					{}
				)
			]);
		}
	)
);
