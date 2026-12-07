ALTER TABLE workspaces
    ADD COLUMN receivable_days INTEGER CHECK (receivable_days BETWEEN 0 AND 365),
    ADD COLUMN payable_days INTEGER CHECK (payable_days BETWEEN 0 AND 365),
    ADD CHECK ((receivable_days IS NULL) = (payable_days IS NULL));
