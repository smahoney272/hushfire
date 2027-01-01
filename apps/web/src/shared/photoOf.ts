/** Where the server has a photo someone uploaded, or nothing if they have none. */
export const photoOf = (id: string | null | undefined): string | undefined =>
  id ? `/api/photos/${id}` : undefined;
