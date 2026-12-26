import { v } from 'convex/values';
import { literals } from 'convex-helpers/validators';
import { defineTable } from 'convex/server';

export const countrySchema = v.object({
	name: v.string(),
	code: v.string(),
	continent: v.string(),
	phoneNumberPrefix: v.float64(),
	autocompletionField: v.string(),
	provinceKey: literals(
		'COUNTY',
		'EMIRATE',
		'GOVERNORATE',
		'PREFECTURE',
		'PROVINCE',
		'REGION',
		'STATE_AND_TERRITORY',
		'STATE'
	),
	labels: v.object({
		address1: v.string(),
		address2: v.string(),
		city: v.string(),
		company: v.string(),
		country: v.string(),
		firstName: v.string(),
		lastName: v.string(),
		phone: v.string(),
		postalCode: v.string(),
		zone: v.string()
	}),
	optionalLabels: v.object({
		address2: v.string()
	}),
	formatting: v.object({
		edit: v.string(),
		show: v.string()
	}),
	zones: v.array(
		v.object({
			code: v.string(),
			name: v.string()
		})
	)
});

export const countryAddressLayoutsTableSchema = defineTable({
	countries: v.array(countrySchema)
});
