import { newId } from "@open-workspace/client-core/id";

/** A booking's request id: sent again after a lost answer, it reaches the calendar once. */
export const bookingRequestId = newId;
