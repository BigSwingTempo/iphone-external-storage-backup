export function selectedFiles(scan, limit, order) {
  const items = [...(scan?.items || [])];
  if (order !== 'catalog') items.sort((a, b) => {
    if (a.date == null && b.date == null) return a.id - b.id;
    if (a.date == null) return 1;
    if (b.date == null) return -1;
    return (order === 'newest' ? b.date - a.date : a.date - b.date) || a.id - b.id;
  });
  return Number(limit) === 0 ? items : items.slice(0, Number(limit));
}
