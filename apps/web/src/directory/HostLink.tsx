interface HostLinkProps {
  url: string;
  /** Whether it works as a link for whoever's looking. */
  opens: boolean;
}

/** An address a host wrote. It's always shown whole, so nobody's surprised by where it goes. */
export function HostLink({ url, opens }: HostLinkProps) {
  if (!opens) return url;
  return (
    <a href={url} target="_blank" rel="noopener noreferrer nofollow">
      {url}
    </a>
  );
}
