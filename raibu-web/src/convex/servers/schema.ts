import { literals } from 'convex-helpers/validators';
import { v } from 'convex/values';
import { defineTable } from 'convex/server';

export const serversTableSchema = defineTable({
	domain: v.string(),

	hashedApiKey: v.string(),

	latitude: v.float64(),
	longitude: v.float64(),
	locationName: v.string()
})
	.index('by_hashed_api_key', ['hashedApiKey'])
	.index('by_domain', ['domain']);

export const incidentsTableSchema = defineTable({
	message: v.string(),
	beganAt: v.int64(),
	type: literals('healthy', 'degradation', 'outage')
});
