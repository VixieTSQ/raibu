import {
	customerTableSchema,
	customerTableTriggers,
	invoiceTableSchema,
	invoiceTableTriggers,
	paymentMethodTableSchema,
	paymentMethodTableTriggers,
	stripeInvalidateTasksTableSchema,
	stripeUserTasksTableSchema,
	stripeUserTasksTableTriggers,
	subscriptionTableSchema
} from './stripe/schema';
import { activeStreamsTableSchema, activeStreamsTableTriggers, authenticationTokensTableTriggers, emailVerificationCodesTableTriggers, sessionTableSchema, sessionTableTriggers, streamsTableSchema, streamsTableTriggers, userTableTriggers } from './user/schema';
import {
	incidentsTableSchema,
	serversTableSchema
} from './servers/schema';
import { siteConfigOptionsTableSchema } from './siteConfig/schema';
import { countryAddressLayoutsTableSchema } from './countryAddressLayouts/schema';
import {
	userTableSchema,
	emailVerificationCodesTableSchema,
	authenticationTokensTableSchema
} from './user/schema';
import { defineSchema } from 'convex/server';

const schema = defineSchema({
	users: userTableSchema,
	emailVerificationCodes: emailVerificationCodesTableSchema,
	authenticationTokens: authenticationTokensTableSchema,
	streams: streamsTableSchema,
	activeStreams: activeStreamsTableSchema,
	sessions: sessionTableSchema,

	customers: customerTableSchema,
	stripeInvalidateTasks: stripeInvalidateTasksTableSchema,
	stripeUserTasks: stripeUserTasksTableSchema,
	subscriptions: subscriptionTableSchema,
	paymentMethods: paymentMethodTableSchema,
	invoices: invoiceTableSchema,

	countryAddressLayouts: countryAddressLayoutsTableSchema,

	siteConfigOptions: siteConfigOptionsTableSchema,

	servers: serversTableSchema,
	incidents: incidentsTableSchema,
})
export default schema;

export const triggers = {
	users: userTableTriggers.triggers,
	emailVerificationCodes: emailVerificationCodesTableTriggers.triggers,
	authenticationTokens: authenticationTokensTableTriggers.triggers,
	streams: streamsTableTriggers.triggers,
	activeStreams: activeStreamsTableTriggers.triggers,
	sessions: sessionTableTriggers.triggers,
	customers: customerTableTriggers.triggers,
	stripeUserTasks: stripeUserTasksTableTriggers.triggers,
	paymentMethods: paymentMethodTableTriggers.triggers,
	invoices: invoiceTableTriggers.triggers
} as const;
