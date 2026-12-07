-- A payment the owner said is none names its rhythm by a code of its own (#190), no longer by the word the window
-- shows, so a changed word brings back none of them.
UPDATE recurring_none
SET rhythm = CASE rhythm
    WHEN 'monatlich' THEN 'monthly'
    WHEN 'vierteljährlich' THEN 'quarterly'
    WHEN 'jährlich' THEN 'yearly'
    ELSE rhythm
END;
