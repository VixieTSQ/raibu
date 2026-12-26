import z from 'zod/v4';
import type { Country } from '../../addressLayout';
import type { CheckFn } from 'zod/v4/core';
import { zxcvbn, zxcvbnOptions } from '@zxcvbn-ts/core';
import * as zxcvbnCommonPackage from '@zxcvbn-ts/language-common';
import * as zxcvbnEnPackage from '@zxcvbn-ts/language-en';

type IssueIdentifier = { code: z.core.$ZodIssue['code'] };
type FormSchemaRegistryEntry = { ignoreUnlessSubmit: IssueIdentifier[] };
export const formSchemaRegistry = z.registry<FormSchemaRegistryEntry>();

const optionalFormField = (field: z.ZodString) => {
	return z
		.union([field, z.string().trim().length(0)])
		.optional()
		.transform((value) => (value === '' ? undefined : value));
};

zxcvbnOptions.setOptions({
	dictionary: {
		...zxcvbnCommonPackage.dictionary,
		...zxcvbnEnPackage.dictionary
	},
	graphs: zxcvbnCommonPackage.adjacencyGraphs,
	useLevenshteinDistance: true,
	translations: zxcvbnEnPackage.translations
});

export const emailRegex = /^[\S\s]+@[\S\s]+$/;

export const loginEmail = z
	.string()
	.trim()
	.toLowerCase()
	.min(1, 'This is required.')
	.max(255, 'Must be below 255 characters.');
export const loginPassword = z
	.string()
	.min(1, 'This is required.')
	.max(255, 'Must be below 255 characters.');

export const password = loginPassword
	.clone()
	.min(8, 'Must be at least 8 characters long.')
	.check((ctx) => {
		const result = zxcvbn(ctx.value);

		if (result.score <= 2) {
			ctx.issues.push({
				code: 'custom',
				message: result.feedback.warning === null ?
					'Password is too weak' :
					`Password too weak: ${result.feedback.warning}`,
				input: ctx.value
			});
		}
	});
export const email = loginEmail.clone().regex(emailRegex, 'Must be a valid email.');

export const name = z
	.string()
	.min(1, 'This is required')
	.max(5000, 'Cannot be more than 5000 characters');

export const maxConcurrentViewers = z.literal([80, 125, 200, 300, 500, 800]);
export const maxConcurrentStreams = z.literal([1, 2, 3, 6]);
export const maxBitrate = z.literal(['3000 kbps', '6000 kbps', '8000 kbps']);

export const plan = z.strictObject({
	maxConcurrentViewers: z.coerce.number().pipe(maxConcurrentViewers),
	maxConcurrentStreams: z.coerce.number().pipe(maxConcurrentStreams),
	maxBitrate
});

const addressCommon = (countries: Country[]) => {
	const validCountryCodes = countries.map((country) => country.code);

	return z.strictObject({
		country: z.literal(validCountryCodes, 'Not a valid country'),
		address1: z
			.string()
			.min(1, 'This is required')
			.max(5000, 'Cannot be more than 5000 characters'),
		address2: optionalFormField(
			z.string().max(5000, 'Cannot be more than 5000 characters')
		).optional(),
		city: optionalFormField(z.string().max(5000, 'Cannot be more than 5000 characters')).optional(),
		zone: optionalFormField(z.string().max(5000, 'Cannot be more than 5000 characters')).optional(),
		postalCode: optionalFormField(
			z
				.string()
				.trim()
				.min(4, 'Must be at least 4 characters')
				.max(10, 'Cannot be more than 10 characters')
		)
			.register(formSchemaRegistry, {
				ignoreUnlessSubmit: [{ code: 'too_small' }]
			})
			.optional()
	});
};
const addressCheck =
	(countries: Country[]): CheckFn<z.output<ReturnType<typeof addressCommon>>> =>
		(ctx) => {
			const country = countries.find((country) => country.code === ctx.value.country)!;

			const fieldsToCheck = [
				{ fieldName: 'city', templateMapping: '{city}', value: ctx.value.city },
				{ fieldName: 'zone', templateMapping: '{province}', value: ctx.value.zone },
				{ fieldName: 'postalCode', templateMapping: '{zip}', value: ctx.value.postalCode }
			];
			fieldsToCheck.forEach((field) => {
				if (
					(field.value === undefined && country.formatting.edit.includes(field.templateMapping)) ||
					(field.value !== undefined && !country.formatting.edit.includes(field.templateMapping))
				)
					ctx.issues.push({
						code: 'custom',
						message:
							field.value === undefined
								? 'This is required'
								: `${field.fieldName} can't be defined because ${country.name} doesn't use it for addressing`,
						path: [field.fieldName],
						input: ctx.value
					});
			});
		};
export const address = (countries: Country[]) => {
	return addressCommon(countries).check(addressCheck(countries));
};
export const addressWithName = (countries: Country[]) => {
	return addressCommon(countries)
		.extend({
			name
		})
		.check(addressCheck(countries));
};

export const signUpSchema = z.strictObject({
	email: email.clone().register(formSchemaRegistry, {
		ignoreUnlessSubmit: [{ code: 'invalid_format' }]
	}),
	password,
	captchaToken: z.string()
});

export const logInSchema = z.strictObject({
	email: loginEmail,
	password: loginPassword,
	captchaToken: z.string()
});
export const resetPasswordRequestSchema = z.strictObject({
	email: loginEmail,
	captchaToken: z.string()
});

export const verifyEmailSchema = z.strictObject({
	code: z.string().length(6).register(formSchemaRegistry, {
		ignoreUnlessSubmit: [{ code: 'too_small' }]
	})
});

export const updateNameSchema = z.strictObject({
	name
});
export const updateEmailSchema = z.strictObject({
	newEmail: email.clone().register(formSchemaRegistry, {
		ignoreUnlessSubmit: [{ code: 'invalid_format' }]
	}),
	password: loginPassword
});
export const updatePasswordSchema = z.strictObject({
	oldPassword: loginPassword,
	newPassword: password
});

export const deleteAccountSchema = z.strictObject({
	confirmation: z.preprocess((data) => {
		if (typeof data === 'string') return data.toLowerCase();

		return data;
	}, z.literal('delete my raibu account')),
	password: loginPassword
});

export const searchSchema = z.strictObject({
	search: optionalFormField(z.string())
});

export const removeIssues = (error: z.ZodError, ignorableIssues: IssueIdentifier[]) => {
	for (let index = 0; index < error.issues.length; index++) {
		const issue = error.issues[index];

		const ignore =
			ignorableIssues.find(
				(ignorableIssue) => ignorableIssue.code === issue.code && issue.path.length === 0
			) !== undefined;
		if (ignore) {
			error.issues.splice(index, 1);
			index -= 1;
		}
	}

	return error;
};
