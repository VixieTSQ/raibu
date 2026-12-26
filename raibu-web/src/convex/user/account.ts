import {
	loginPassword,
	logInSchema,
	password as zPassword,
	resetPasswordRequestSchema,
	signUpSchema,
	updateEmailSchema,
	updatePasswordSchema,
	verifyEmailSchema,
} from '../../lib/components/form/schemas';
import { action, internalMutation, internalQuery, mutation, query } from '../_generated/server';
import { createArgs, createZodArgs } from '../dbUtils/args';
import { createSession, reauthenticateSession, type VSessionToken, vSessionToken, withUser } from './session';
import { lockAccount, signupUser, userRateLimiter, verifyLogin, verifyPassword } from '.';
import { type Infer, v } from 'convex/values';
import { api, internal } from '../_generated/api';
import { baseDatabaseMod, baseActionMod } from '../dbUtils';
import {
	sendAccountLockNotificationEmail,
	sendEmailVerificationEmail,
	sendPasswordResetAlertEmail,
	sendPasswordResetRequestEmail
} from '../email';
import { getSignupDisabledMessage, getWebJwtKey } from '../siteConfig/';
import { deleteAllIn, succeed, type Success } from '../utils';
import { assert } from '../utils';
import { hash } from './password';
import z from 'zod/v4';
import { enqueueUserTask } from '../stripe/userTasks';
import { getTurnstileResult } from '../turnstile';
import { geolocationWithoutSessionJwt, geolocationWithSessionJwt, verifyGeolocationJwt } from '../../lib/geolocation';

export const getJwtKey = internalQuery(
	baseDatabaseMod(
		createArgs({}),
		async (ctx) => {
			const jwtKey = await getWebJwtKey(ctx);
			assert(jwtKey !== null);

			return jwtKey.webJwtKey;
		}
	)
);
export const updatePassword = action(
	baseActionMod(
		createZodArgs(updatePasswordSchema.shape)
			.overwriteConvex({
				sessionToken: vSessionToken,
				geolocationJwt: geolocationWithSessionJwt
			}),
		async (ctx, { sessionToken, newPassword, oldPassword, geolocationJwt }): Promise<{
			errors: string[],
			properties?: {
				oldPassword?: { errors: string[] } | undefined
				newPassword?: { errors: string[] } | undefined
			}
		} | Success<Infer<typeof vSessionToken>>> => {
			const jwtKey = await ctx.runQuery(internal.user.account.getJwtKey);

			const geolocation = await verifyGeolocationJwt(geolocationJwt, jwtKey);
			if (geolocation === undefined) return {
				errors: ["An unexpected error occurred. Please try again."],
			};

			const hashedNewPassword = hash(newPassword);

			const result = await ctx.runMutation(
				internal.user.account.updatePasswordInner,
				{ oldPassword, hashedNewPassword, geolocation, sessionToken }
			);

			return result;
		}
	)
);
export const updatePasswordInner = internalMutation(
	withUser(
		createArgs({
			oldPassword: v.string(),
			hashedNewPassword: v.string(),
			geolocation: v.object({
				sessionId: v.id('sessions'),
				countryCode: v.string(),
				regionCode: v.string(),
				city: v.string()
			})
		}),
		async (ctx, { session, user, oldPassword, hashedNewPassword, geolocation }) => {
			await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

			if (geolocation.sessionId !== session._id) return {
				errors: ["An unexpected error occurred. Please try again."],
			};

			const result = await verifyPassword(ctx, user._id, oldPassword);
			assert(!('error' in result) || result.error === 'Password is invalid');

			if ('error' in result) {
				return {
					errors: [],
					properties: { oldPassword: { errors: ['Incorrect password'] } }
				};
			}

			const [_, { token: sessionToken }] = await Promise.all([
				ctx.db.patch(user._id, { hashedPassword: hashedNewPassword }),
				reauthenticateSession(ctx, session._id),
				sendPasswordResetAlertEmail(ctx, user._id, geolocation)
			]);

			return succeed(sessionToken);
		}
	)
);

export const deleteAccount = mutation(
	withUser(
		createZodArgs({
			confirmation: z.literal('delete my raibu account'),
			password: loginPassword
		}),
		async (ctx, { user, password }) => {
			await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

			{
				const result = await verifyPassword(ctx, user._id, password);
				assert(!('error' in result) || result.error === 'Password is invalid');

				if ('error' in result) {
					return {
						errors: [],
						properties: { password: { errors: ['Incorrect password'] } }
					};
				}
			}

			return succeed(await enqueueUserTask(ctx, user._id, { type: "deleteUser", cancelling: false }));
		}
	)
);

export const updateEmail = mutation(
	withUser(createZodArgs(updateEmailSchema.shape), async (ctx, { user, newEmail, password }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		{
			const result = await verifyPassword(ctx, user._id, password);
			assert(!('error' in result) || result.error === 'Password is invalid');

			if ('error' in result) {
				return {
					errors: [],
					properties: { password: { errors: ['Incorrect password'] } }
				};
			}
		}

		await userRateLimiter.limit(ctx, 'updateEmailVerificationSend', {
			key: user._id,
			throws: true
		});

		await sendEmailVerificationEmail(ctx, { type: 'changeEmail', userId: user._id, to: newEmail });
	})
);

export const signup = action(
	baseActionMod(
		createZodArgs(signUpSchema.shape),
		async (
			ctx,
			{ email, password, captchaToken }
		): Promise<Success<string> | z.core.$ZodErrorTree<z.output<typeof signUpSchema>>> => {
			{
				const verified = await getTurnstileResult(captchaToken);
				if (!verified) return { errors: ['Captcha failed'] };
			}

			const result = await ctx.runMutation(internal.user.account.signupInner, {
				email,
				password
			});

			if (typeof result === 'object') {
				return {
					errors: [],
					properties: {
						email: {
							errors: ['A user with this email already exists']
						}
					}
				};
			} else {
				return succeed(result);
			}
		}
	)
);
export const signupInner = internalMutation(
	baseDatabaseMod(
		createArgs({
			email: v.string(),
			password: v.string()
		}),
		async (ctx, { email, password }) => {
			const signupDisabledMessage = await getSignupDisabledMessage(ctx);
			if (signupDisabledMessage !== null) {
				return { error: signupDisabledMessage.message };
			}

			const result = await signupUser(ctx, email, password);
			if ('error' in result) {
				return {
					errors: [],
					properties: {
						email: {
							errors: ['A user with this email already exists']
						}
					}
				};
			}

			return result.session.token;
		}
	)
);

export const accountLockMessage =
	'Too many failed login attempts. Your account has been locked. Check your email to unlock it.';
export const login = action(
	baseActionMod(
		createZodArgs(logInSchema.shape),
		async (
			ctx,
			{ email, password, captchaToken }
		): Promise<
			Success<string> | { errors: [typeof accountLockMessage | 'Incorrect email or password' | 'Captcha failed'] }
		> => {
			{
				const verified = await getTurnstileResult(captchaToken);
				if (!verified) return {
					errors: ['Captcha failed']
				};
			}

			const result: string | { error: typeof accountLockMessage | 'Incorrect email or password' } =
				await ctx.runMutation(internal.user.account.loginInner, { email, password });
			if (typeof result === 'object') {
				return {
					errors: [result.error]
				};
			}

			return succeed(result);
		}
	)
);
export const loginInner = internalMutation(
	baseDatabaseMod(
		createArgs({
			email: v.string(),
			password: v.string()
		}),
		async (ctx, { email, password }) => {
			const result = await verifyLogin(ctx, email, password);

			if ('error' in result) {
				if (result.error === 'User is locked') {
					if (
						(
							await userRateLimiter.limit(ctx, 'accountLockNotificationEmail', {
								key: result.user._id
							})
						).ok
					) {
						await sendAccountLockNotificationEmail(ctx, result.user._id);
					}

					return { error: accountLockMessage } as const;
				} else if (
					result.error === 'Password is invalid' ||
					result.error === 'User does not exist'
				) {
					if (result.error === 'Password is invalid') {
						if (
							(await userRateLimiter.limit(ctx, 'userWrongPassword', { key: result.user._id })).ok
						) {
							await lockAccount(ctx, result.user._id);

							return { error: accountLockMessage } as const;
						}
					}

					return { error: 'Incorrect email or password' as const };
				}
			}

			const { token: sessionToken } = await createSession(ctx, result._id);

			await userRateLimiter.reset(ctx, 'userWrongPassword', { key: result._id });

			return sessionToken;
		}
	)
);

export const requestResetPassword = action(
	baseActionMod(
		createZodArgs(resetPasswordRequestSchema.shape),
		async (ctx, { email, captchaToken }) => {
			{
				const verified = await getTurnstileResult(captchaToken);
				if (!verified) return {
					errors: ['Captcha failed']
				};
			}

			await ctx.runMutation(internal.user.account.requestResetPasswordInner, { email });
		}
	)
);
export const requestResetPasswordInner = internalMutation(
	baseDatabaseMod(
		createArgs({
			email: v.string()
		}),
		async (ctx, { email }) => {
			const user = await ctx.db
				.query('users')
				.withIndex('by_email', (q) => q.eq('email', email))
				.unique();

			if (
				user === null ||
				!(await userRateLimiter.limit(ctx, 'passwordResetRequest', { key: user._id })).ok ||
				!user.attributes.isEmailVerified
			)
				return;

			if (user.attributes.isLocked) {
				if (
					(await userRateLimiter.limit(ctx, 'accountLockNotificationEmail', { key: user._id })).ok
				) {
					await sendAccountLockNotificationEmail(ctx, user._id);
				}

				return;
			}

			await sendPasswordResetRequestEmail(ctx, user._id);
		}
	)
);

export const resetPassword = mutation(
	baseDatabaseMod(createZodArgs({
		resetToken: z.string(),
		newPassword: zPassword,
	}).overwriteConvex({
		geolocationJwt: geolocationWithoutSessionJwt
	}), async (ctx, { resetToken, newPassword, geolocationJwt }) => {
		const jwtKey = await getWebJwtKey(ctx);
		assert(jwtKey !== null);

		const geolocation = await verifyGeolocationJwt(geolocationJwt, jwtKey.webJwtKey);
		if (geolocation === undefined) return {
			errors: ["An unexpected error occurred. Please try again."],
		};

		const maybeToken = await ctx.db.query('authenticationTokens')
			.withIndex('by_token_and_type', (q) => q.eq('token', resetToken).eq('type', "passwordReset"))
			.unique();
		if (maybeToken === null) return {
			errors: ["An unexpected error occurred. Please try resetting your password from the beginning again."]
		};

		const user = await ctx.db.get(maybeToken.userId);
		if (user === null) return {
			errors: ["An unexpected error occurred. Please try resetting your password from the beginning again."]
		};

		const hashedPassword = hash(newPassword);
		const [_, { token: sessionToken }] = await Promise.all([
			ctx.db.patch(user._id, { hashedPassword }),
			deleteAllIn(
				ctx,
				ctx.db.query('sessions').withIndex('by_user_id', (q) => q.eq('userId', user._id))
			).then(() => createSession(ctx, user._id)),
			sendPasswordResetAlertEmail(ctx, user._id, geolocation)
		]);

		return succeed({
			sessionToken
		});
	})
);

export const signout = mutation(
	withUser(createArgs({}), async (ctx, { session }) => {
		await ctx.db.delete(session._id);
	}, { isVerified: "indifferent" })
);

export const getSendVerificationEmailTimeout = query(
	withUser(createArgs({}), async (ctx, { user }) => {
		if (user.attributes.isEmailVerified) {
			return await userRateLimiter.getValue(ctx, 'updateEmailVerificationSend', { key: user._id });
		} else {
			return await userRateLimiter.getValue(ctx, 'currentEmailVerificationSend', { key: user._id });
		}
	}, { isVerified: "indifferent" })
);
export const sendVerifyCurrentEmailVerificationEmail = mutation(
	withUser(
		createArgs({}),
		async (ctx, { user }) => {
			await userRateLimiter.limit(ctx, 'currentEmailVerificationSend', {
				key: user._id,
				throws: true
			});

			await sendEmailVerificationEmail(ctx, { type: 'verifyCurrentEmail', userId: user._id });
		},
		{ isVerified: 'requiredNot' }
	)
);
export const resendChangeEmailVerificationEmail = mutation(
	withUser(
		createArgs({
			email: v.string()
		}),
		async (ctx, { user, email }) => {
			await userRateLimiter.limit(ctx, 'updateEmailVerificationSend', {
				key: user._id,
				throws: true
			});

			const code = await ctx.db
				.query('emailVerificationCodes')
				.withIndex('by_user_and_type_and_new_email', (q) =>
					q.eq('userId', user._id).eq('data.type', 'replace').eq('data.newEmail', email)
				)
				.unique();
			if (code === null) {
				return { status: "expired" as const };
			}

			assert(code.data.type === 'replace');

			await sendEmailVerificationEmail(ctx, {
				type: 'changeEmail',
				userId: user._id,
				to: code.data.newEmail
			});

			return { status: "sent" as const };
		},
		{ isVerified: 'required' }
	)
);

export const verifyEmail = mutation(
	withUser(createZodArgs(verifyEmailSchema.shape), async (ctx, { session, code, user }) => {
		await userRateLimiter.limit(ctx, 'emailVerificationAttempt', { key: user._id, throws: true });

		const emailVerificationCode = await ctx.db
			.query('emailVerificationCodes')
			.withIndex('by_code_and_user', (q) => q.eq('code', code).eq('userId', user._id))
			.unique();
		if (
			emailVerificationCode === null ||
			(user.attributes.isEmailVerified && emailVerificationCode.data.type === 'new') ||
			(!user.attributes.isEmailVerified && emailVerificationCode.data.type === 'replace')
		) {
			return { errors: ['Code is incorrect'] };
		}

		const [newSession] = await Promise.all([
			reauthenticateSession(ctx, session._id),
			ctx.db.delete(emailVerificationCode._id),
			emailVerificationCode.data.type === 'new'
				? ctx.db.patch(user._id, { attributes: { ...user.attributes, isEmailVerified: true } })
				: ctx.db.patch(user._id, { email: emailVerificationCode.data.newEmail })
		]);

		return succeed(newSession.token);
	}, { isVerified: "indifferent" })
);


export const unlock = mutation(
	baseDatabaseMod(createArgs({
		unlockToken: v.string()
	}), async (ctx, { unlockToken }): Promise<
		| { result: "doesNotExist" }
		| { result: "success", sessionToken: Infer<VSessionToken> }
	> => {
		const maybeToken = await ctx.db.query('authenticationTokens')
			.withIndex('by_token_and_type', (q) => q.eq('token', unlockToken).eq('type', "accountLocked"))
			.unique();
		if (maybeToken === null) return {
			result: "doesNotExist" as const
		};

		const user = await ctx.db.get(maybeToken.userId);
		if (user === null) return {
			result: "doesNotExist" as const
		};

		await ctx.db.patch(user._id, {
			attributes: {
				...user.attributes,
				isLocked: false
			}
		});

		const { token: sessionToken } = await createSession(ctx, user._id);

		return {
			result: "success" as const,
			sessionToken
		}
	})
);