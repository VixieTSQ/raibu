import { v } from 'convex/values';
import { defineTable } from 'convex/server';

export const schema = v.union(
	v.object({
		option: v.literal('topAlert'),
		message: v.string(),
		alertId: v.string()
	}),
	v.object({
		option: v.literal('disableSignup'),
		message: v.string()
	}),
	v.object({
		option: v.literal('webJwtKey'),
		webJwtKey: v.string()
	})
);
export const siteConfigOptionsTableSchema = defineTable(schema)
	.index('by_option', ['option']);
